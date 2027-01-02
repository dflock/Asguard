//! `site.toml` and Profiles (plan v5 §0, issue #2).
//!
//! A site is configured by one `site.toml`. A Profile is a named
//! `[profiles.<name>]` table that holds any of the same settings plus
//! `attributes`. A build applies the Profiles it is given in order, on top of
//! the base settings, so a later Profile wins. See `docs/site-toml.md`.

use std::{
    collections::BTreeMap,
    fmt, fs, io,
    num::NonZeroU32,
    ops::Range,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, Serializer};
use toml::Spanned;

use crate::{
    collections::{Collection, Membership, SortKey},
    diagnostics::FailureLevel,
    urls::{DEFAULT_PAGE_URL, Pattern, UrlStyle, check_static_url},
};
use url::Url;

/// The file name Asguard reads in the site directory.
pub const FILE_NAME: &str = "site.toml";

/// The Profile Asguard defines even when `site.toml` doesn't. It publishes
/// Drafts and sets the `draft` attribute. A `[profiles.draft]` table adds to it.
pub const DRAFT_PROFILE: &str = "draft";

/// The default for `words_per_minute`: 250, as Pelican's `post_stats`.
pub const DEFAULT_WORDS_PER_MINUTE: NonZeroU32 = NonZeroU32::new(250).unwrap();

/// The default for `timezone`.
pub const DEFAULT_TIMEZONE: &str = "UTC";

/// The default for `content`.
pub const DEFAULT_CONTENT_DIR: &str = "content";

/// The default for `output`.
pub const DEFAULT_OUTPUT_DIR: &str = "output";

/// The default for `includes.max_total_bytes`: 64 MiB, acdc's own default.
pub const DEFAULT_MAX_TOTAL_INCLUDE_BYTES: u64 = 64 * 1024 * 1024;

/// Attributes Asguard sets itself, which `site.toml` can't set. Names are
/// compared ignoring case, as acdc does.
pub const RESERVED_ATTRIBUTES: &[&str] = &[
    // Set by Asguard in every parse (plan v5 §3).
    "env",
    "env-site",
    "site-gen",
    "site-gen-asguard",
    "site-title",
    "site-url",
    "experimental",
    "data-uri",
    "docinfodir",
    // Built-in page attributes (#8).
    "page-relative-src-path",
    "page-url",
    "page-edit-url",
    "page-origin-url",
    "page-origin-refname",
    // Settings acdc only takes from the application, which a site would
    // otherwise get through `[attributes]`. Remote includes and front matter
    // need their own settings first.
    "allow-uri-read",
    "skip-front-matter",
];

/// The HTML acdc writes for Pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HtmlVariant {
    /// Asciidoctor's HTML, with `<div>` wrappers, so Asciidoctor stylesheets
    /// work.
    #[default]
    Standard,
    /// Semantic HTML5 (`<section>`, `<aside>`, `<figure>`), like Asciidoctor's
    /// `html5s` backend.
    Semantic,
}

/// A site's settings after the requested Profiles are applied.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "`publish_drafts`, `feeds`, `sitemap` and `strict` are independent `site.toml` switches"
)]
pub struct SiteConfig {
    /// The Profiles applied, in the order given. They are part of every
    /// Page's build key.
    pub profiles: Vec<String>,
    /// The site title, given to documents as `site-title`.
    pub title: String,
    /// The IANA time zone for dates without an offset.
    pub timezone: String,
    /// The author of Pages whose header names none.
    pub author: Option<String>,
    /// The content folder, relative to the site directory. Includes can read
    /// anything in the site directory, not only the content folder.
    pub content: PathBuf,
    /// The Output Folder, relative to the site directory, where the build
    /// writes the site.
    pub output: PathBuf,
    /// The Theme folder, relative to the site directory. Its `templates/`
    /// come after the site's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<PathBuf>,
    /// Patterns for Static folders, besides `static/` (see
    /// [`crate::discovery::Pattern`]).
    #[serde(rename = "static")]
    pub static_folders: Vec<String>,
    /// Patterns for Partial folders, besides `partials/`.
    pub partials: Vec<String>,
    /// Patterns for files and folders that aren't part of the site.
    pub ignore: Vec<String>,
    /// The absolute site URL, ending in `/`, given to documents as
    /// `site-url`. Without one, links are root-relative and no Feeds or
    /// sitemap are written.
    #[serde(serialize_with = "serialize_url")]
    pub url: Option<Url>,
    /// Whether Drafts are published.
    pub publish_drafts: bool,
    /// Whether Feeds are written.
    pub feeds: bool,
    /// Whether the sitemap is written.
    pub sitemap: bool,
    /// The most bytes of included content one Page can read.
    pub max_total_include_bytes: u64,
    /// When diagnostics make the build fail. `--failure-level` overrides it.
    pub failure_level: FailureLevel,
    /// Whether recovered content, undefined attributes and unknown inline
    /// macros are errors rather than warnings. `--strict` turns it on.
    pub strict: bool,
    /// The reading speed that reading time is worked out from (#18).
    pub words_per_minute: NonZeroU32,
    /// Which HTML acdc writes for Pages.
    pub html_variant: HtmlVariant,
    /// How a URL with no explicit ending ends (see [`crate::urls`]).
    pub url_style: UrlStyle,
    /// The URL pattern for Pages outside a Collection.
    pub page_url: String,
    /// Remapped Static File URLs: a source path, or a folder ending in `/`,
    /// to a root-relative URL.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub static_urls: BTreeMap<String, String>,
    /// The Collections, by name (see [`crate::collections`]). No two hold
    /// the same Page.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub collections: BTreeMap<String, Collection>,
    /// Site attributes from the base `[attributes]` table. Documents can
    /// override them.
    pub attributes: BTreeMap<String, Attribute>,
    /// Attributes from the applied Profiles, then CLI `-a`. Documents can't
    /// override them.
    pub locked_attributes: BTreeMap<String, Attribute>,
    /// Soft-set CLI attributes (`-a name=value@`). They win over the folder
    /// layers, and documents can override them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub soft_attributes: BTreeMap<String, Attribute>,
    /// The `[extra]` table: free-form settings for layouts, which see it as
    /// `site.extra`. Asguard doesn't read it. A Profile's `[extra]` replaces
    /// the same top-level keys.
    #[serde(skip_serializing_if = "toml::Table::is_empty")]
    pub extra: toml::Table,
}

impl SiteConfig {
    /// Add attributes given on the command line with `-a`, as in
    /// Asciidoctor: `name=value`, `name` (set, empty), or `name!` or `!name`
    /// (unset). They're locked, after the Profiles' attributes, so they win
    /// over them. A trailing `@` (`name=value@`, `name@`) makes a soft set,
    /// which documents can override.
    ///
    /// # Errors
    ///
    /// Returns what's wrong with the first bad one.
    pub fn lock_cli_attributes<S: AsRef<str>>(&mut self, specs: &[S]) -> Result<(), String> {
        for spec in specs {
            let spec = spec.as_ref();
            let (soft, (name, value)) = match spec.strip_suffix('@') {
                Some(rest) => (true, cli_attribute(rest, spec)?),
                None => (false, cli_attribute(spec, spec)?),
            };
            let (into, other) = if soft {
                (&mut self.soft_attributes, &mut self.locked_attributes)
            } else {
                (&mut self.locked_attributes, &mut self.soft_attributes)
            };
            other.retain(|existing, _| !existing.eq_ignore_ascii_case(&name));
            into.insert(name, value);
        }
        Ok(())
    }

    /// The Collection that holds the Page at `source`, a path in the Content
    /// Folder, and its name.
    #[must_use]
    pub fn collection_of(&self, source: &Path) -> Option<(&str, &Collection)> {
        self.collections
            .iter()
            .find(|(_, collection)| collection.holds(source))
            .map(|(name, collection)| (name.as_str(), collection))
    }

    /// The Collection that holds the Page at `source`, and the first folder
    /// below the Collection's, as [`crate::meta::page_meta`] takes them.
    #[must_use]
    pub fn membership(&self, source: &Path) -> Option<Membership<'_>> {
        let (name, collection) = self.collection_of(source)?;
        Some(Membership {
            name,
            subfolder: collection.subfolder(source),
        })
    }

    /// The site time zone. `timezone` was checked when the file was loaded.
    #[must_use]
    pub fn time_zone(&self) -> jiff::tz::TimeZone {
        jiff::tz::TimeZone::get(&self.timezone).unwrap_or(jiff::tz::TimeZone::UTC)
    }
}

/// The value given to an AsciiDoc attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attribute {
    /// Set, with this value. `true` in `site.toml` sets an empty value.
    Set(String),
    /// Unset, written `false` in `site.toml`.
    Unset,
}

impl Serialize for Attribute {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Set(value) => serializer.serialize_str(value),
            Self::Unset => serializer.serialize_bool(false),
        }
    }
}

#[expect(
    clippy::ref_option,
    reason = "serde's serialize_with passes a reference to the field"
)]
fn serialize_url<S: Serializer>(url: &Option<Url>, serializer: S) -> Result<S::Ok, S::Error> {
    match url {
        Some(url) => serializer.serialize_str(url.as_str()),
        None => serializer.serialize_none(),
    }
}

/// Why `site.toml` couldn't be used.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file couldn't be read.
    #[error("can't read {}: {source}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// The file isn't valid TOML, or a setting is wrong.
    #[error("{0}")]
    Invalid(Located),
    /// A requested Profile isn't defined.
    #[error("{}", unknown_profile_message(name, known))]
    UnknownProfile {
        /// The name requested.
        name: String,
        /// The Profiles that exist, sorted.
        known: Vec<String>,
    },
}

fn unknown_profile_message(name: &str, known: &[String]) -> String {
    if name.is_empty() {
        return "empty Profile name in --profile".to_owned();
    }
    let known = known
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("unknown Profile `{name}`; the site defines {known}")
}

/// A problem in `site.toml`, at a place in the file when there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// The file.
    pub path: PathBuf,
    /// Byte range in the file, if the problem has a place.
    pub span: Option<Range<usize>>,
    /// 1-based line and column (in characters) of the start of `span`.
    pub line_column: Option<(usize, usize)>,
    /// What's wrong.
    pub message: String,
}

impl fmt::Display for Located {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.path.display())?;
        if let Some((line, column)) = self.line_column {
            write!(f, ":{line}:{column}")?;
        }
        write!(f, ": {}", self.message)
    }
}

/// One layer of settings: the base of `site.toml`, or one Profile.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layer {
    title: Option<Spanned<String>>,
    timezone: Option<Spanned<String>>,
    author: Option<String>,
    content: Option<Spanned<String>>,
    output: Option<Spanned<String>>,
    theme: Option<Spanned<String>>,
    #[serde(rename = "static")]
    static_folders: Option<Vec<Spanned<String>>>,
    partials: Option<Vec<Spanned<String>>>,
    ignore: Option<Vec<Spanned<String>>>,
    url: Option<Spanned<String>>,
    publish_drafts: Option<bool>,
    feeds: Option<Toggle>,
    sitemap: Option<Toggle>,
    includes: Option<Includes>,
    failure_level: Option<FailureLevel>,
    strict: Option<bool>,
    words_per_minute: Option<NonZeroU32>,
    html_variant: Option<HtmlVariant>,
    url_style: Option<UrlStyle>,
    page_url: Option<Spanned<String>>,
    static_urls: Option<StaticUrlTable>,
    /// Only allowed in the base layer.
    collections: Option<Spanned<CollectionTable>>,
    #[serde(default)]
    attributes: BTreeMap<Spanned<String>, RawAttribute>,
    #[serde(default)]
    extra: toml::Table,
    /// Only allowed in the base layer.
    profiles: Option<Spanned<BTreeMap<Spanned<String>, Layer>>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Toggle {
    enabled: Option<Spanned<bool>>,
}

/// `[collections]` as written.
type CollectionTable = BTreeMap<Spanned<String>, RawCollection>;

/// One `[collections.<name>]` table as written.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCollection {
    folder: Spanned<String>,
    permalink: Spanned<String>,
    sort: Option<SortKey>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Includes {
    max_total_bytes: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum RawAttribute {
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
}

impl From<RawAttribute> for Attribute {
    fn from(raw: RawAttribute) -> Self {
        match raw {
            RawAttribute::Bool(true) => Self::Set(String::new()),
            RawAttribute::Bool(false) => Self::Unset,
            RawAttribute::Integer(value) => Self::Set(value.to_string()),
            RawAttribute::Float(value) => Self::Set(value.to_string()),
            RawAttribute::String(value) => Self::Set(value),
        }
    }
}

/// Read `site.toml` from `site_dir` and apply `profiles` in order.
///
/// # Errors
///
/// Returns [`ConfigError`] when the file can't be read, isn't valid, or a
/// Profile isn't defined.
pub fn load(site_dir: &Path, profiles: &[String]) -> Result<SiteConfig, ConfigError> {
    let path = site_dir.join(FILE_NAME);
    let source = fs::read_to_string(&path).map_err(|source| ConfigError::Read {
        path: path.clone(),
        source,
    })?;
    parse_in(&source, &path, profiles, Some(site_dir))
}

/// Parse `site.toml` source and apply `profiles` in order. `path` is used in
/// error messages.
///
/// # Errors
///
/// Returns [`ConfigError`] when the source isn't valid or a Profile isn't
/// defined.
pub fn parse(source: &str, path: &Path, profiles: &[String]) -> Result<SiteConfig, ConfigError> {
    parse_in(source, path, profiles, None)
}

/// [`parse`], also checking that the content folder exists when `site_dir`
/// is given.
fn parse_in(
    source: &str,
    path: &Path,
    profiles: &[String],
    site_dir: Option<&Path>,
) -> Result<SiteConfig, ConfigError> {
    let error = |span: Option<Range<usize>>, message: String| {
        ConfigError::Invalid(Located {
            path: path.to_owned(),
            line_column: span.as_ref().map(|span| line_column(source, span.start)),
            span,
            message,
        })
    };

    let mut base: Layer =
        toml::from_str(source).map_err(|err| error(err.span(), err.message().to_owned()))?;

    reserved_attribute(&base.attributes).map_err(|(s, m)| error(Some(s), m))?;

    let defined = profile_layers(base.profiles.take()).map_err(|(s, m)| error(Some(s), m))?;
    let raw_collections = base.collections.take();

    let mut resolved = Resolved::default();
    resolved.apply_base(base);
    resolved.apply_profiles(profiles, defined)?;

    let Some(title) = resolved.title else {
        return Err(error(None, "`title` is required".to_owned()));
    };
    let content =
        content_folder(resolved.content.take(), site_dir).map_err(|(s, m)| error(s, m))?;
    let output = output_folder(resolved.output.take(), &content).map_err(|(s, m)| error(s, m))?;
    let theme = match resolved.theme.take() {
        Some(theme) => {
            Some(theme_folder(&theme, site_dir).map_err(|m| error(Some(theme.span()), m))?)
        }
        None => None,
    };
    let timezone = time_zone_name(resolved.timezone.take()).map_err(|(s, m)| error(s, m))?;
    let static_folders =
        patterns(resolved.static_folders.take(), "static").map_err(|(s, m)| error(s, m))?;
    let partials = patterns(resolved.partials.take(), "partials").map_err(|(s, m)| error(s, m))?;
    let ignore = patterns(resolved.ignore.take(), "ignore").map_err(|(s, m)| error(s, m))?;
    let url = match resolved.url {
        Some(url) => {
            let span = url.span();
            Some(site_url(url.get_ref()).map_err(|message| error(Some(span), message))?)
        }
        None => None,
    };
    let page_url = page_url(resolved.page_url.take()).map_err(|(s, m)| error(s, m))?;
    let static_urls = static_urls(resolved.static_urls.take()).map_err(|(s, m)| error(s, m))?;
    let content_dir = site_dir.map(|dir| dir.join(&content));
    let collections =
        collections(raw_collections, content_dir.as_deref()).map_err(|(s, m)| error(s, m))?;
    let feeds = needs_url(resolved.feeds, url.as_ref(), "feeds").map_err(|(s, m)| error(s, m))?;
    let sitemap =
        needs_url(resolved.sitemap, url.as_ref(), "sitemap").map_err(|(s, m)| error(s, m))?;

    Ok(SiteConfig {
        profiles: profiles.to_vec(),
        title: title.into_inner(),
        timezone,
        author: resolved.author.take(),
        content,
        output,
        theme,
        static_folders,
        partials,
        ignore,
        url,
        publish_drafts: resolved.publish_drafts,
        feeds,
        sitemap,
        max_total_include_bytes: resolved
            .max_total_include_bytes
            .unwrap_or(DEFAULT_MAX_TOTAL_INCLUDE_BYTES),
        failure_level: resolved.failure_level.unwrap_or_default(),
        strict: resolved.strict.unwrap_or_default(),
        words_per_minute: resolved
            .words_per_minute
            .unwrap_or(DEFAULT_WORDS_PER_MINUTE),
        html_variant: resolved.html_variant.unwrap_or_default(),
        url_style: resolved.url_style.unwrap_or_default(),
        page_url,
        static_urls,
        collections,
        attributes: resolved.attributes,
        locked_attributes: resolved.locked_attributes,
        soft_attributes: BTreeMap::new(),
        extra: resolved.extra,
    })
}

/// The Profiles defined in `site.toml`, checked.
fn profile_layers(
    profiles: Option<Spanned<BTreeMap<Spanned<String>, Layer>>>,
) -> Result<BTreeMap<String, Layer>, (Range<usize>, String)> {
    let mut defined = BTreeMap::new();
    if let Some(table) = profiles {
        for (name, layer) in table.into_inner() {
            if !valid_profile_name(name.get_ref()) {
                return Err((
                    name.span(),
                    format!(
                        "Profile name `{}` must start with a lowercase letter or digit and use only lowercase letters, digits, `-` and `_`",
                        name.get_ref()
                    ),
                ));
            }
            if let Some(collections) = &layer.collections {
                return Err((
                    collections.span(),
                    format!(
                        "`collections` can't be set inside the Profile `{}`; Collections are the same in every build",
                        name.get_ref()
                    ),
                ));
            }
            if let Some(nested) = &layer.profiles {
                return Err((
                    nested.span(),
                    format!(
                        "`profiles` can't be set inside the Profile `{}`",
                        name.get_ref()
                    ),
                ));
            }
            reserved_attribute(&layer.attributes)?;
            defined.insert(name.into_inner(), layer);
        }
    }
    Ok(defined)
}

/// Settings as the layers are applied, before validation.
#[derive(Default)]
struct Resolved {
    title: Option<Spanned<String>>,
    timezone: Option<Spanned<String>>,
    author: Option<String>,
    content: Option<Spanned<String>>,
    output: Option<Spanned<String>>,
    theme: Option<Spanned<String>>,
    static_folders: Option<Vec<Spanned<String>>>,
    partials: Option<Vec<Spanned<String>>>,
    ignore: Option<Vec<Spanned<String>>>,
    url: Option<Spanned<String>>,
    publish_drafts: bool,
    feeds: Option<Spanned<bool>>,
    sitemap: Option<Spanned<bool>>,
    max_total_include_bytes: Option<u64>,
    failure_level: Option<FailureLevel>,
    strict: Option<bool>,
    words_per_minute: Option<NonZeroU32>,
    html_variant: Option<HtmlVariant>,
    url_style: Option<UrlStyle>,
    page_url: Option<Spanned<String>>,
    static_urls: Option<StaticUrlTable>,
    attributes: BTreeMap<String, Attribute>,
    locked_attributes: BTreeMap<String, Attribute>,
    extra: toml::Table,
}

impl Resolved {
    /// Apply the Profiles `profiles` names, in order, from those `defined`.
    fn apply_profiles(
        &mut self,
        profiles: &[String],
        defined: BTreeMap<String, Layer>,
    ) -> Result<(), ConfigError> {
        for name in profiles {
            if name == DRAFT_PROFILE {
                self.publish_drafts = true;
                self.locked_attributes
                    .insert(DRAFT_PROFILE.to_owned(), Attribute::Set(String::new()));
            }
            match defined.get(name) {
                Some(layer) => self.apply_profile(layer.clone()),
                None if name == DRAFT_PROFILE => {}
                None => {
                    let mut known: Vec<String> = defined.into_keys().collect();
                    if !known.iter().any(|known| known == DRAFT_PROFILE) {
                        known.push(DRAFT_PROFILE.to_owned());
                        known.sort();
                    }
                    return Err(ConfigError::UnknownProfile {
                        name: name.clone(),
                        known,
                    });
                }
            }
        }
        Ok(())
    }

    fn apply_base(&mut self, mut layer: Layer) {
        let attributes = std::mem::take(&mut layer.attributes);
        self.apply_settings(layer);
        self.attributes.extend(
            attributes
                .into_iter()
                .map(|(k, v)| (k.into_inner(), v.into())),
        );
    }

    fn apply_profile(&mut self, mut layer: Layer) {
        let attributes = std::mem::take(&mut layer.attributes);
        self.apply_settings(layer);
        self.locked_attributes.extend(
            attributes
                .into_iter()
                .map(|(k, v)| (k.into_inner(), v.into())),
        );
    }

    fn apply_settings(&mut self, layer: Layer) {
        self.extra.extend(layer.extra);
        if layer.title.is_some() {
            self.title = layer.title;
        }
        if layer.content.is_some() {
            self.content = layer.content;
        }
        if layer.output.is_some() {
            self.output = layer.output;
        }
        if layer.theme.is_some() {
            self.theme = layer.theme;
        }
        if layer.timezone.is_some() {
            self.timezone = layer.timezone;
        }
        if layer.author.is_some() {
            self.author = layer.author;
        }
        if layer.static_folders.is_some() {
            self.static_folders = layer.static_folders;
        }
        if layer.partials.is_some() {
            self.partials = layer.partials;
        }
        if layer.ignore.is_some() {
            self.ignore = layer.ignore;
        }
        if layer.url.is_some() {
            self.url = layer.url;
        }
        if let Some(publish_drafts) = layer.publish_drafts {
            self.publish_drafts = publish_drafts;
        }
        if let Some(enabled) = layer.feeds.and_then(|toggle| toggle.enabled) {
            self.feeds = Some(enabled);
        }
        if let Some(enabled) = layer.sitemap.and_then(|toggle| toggle.enabled) {
            self.sitemap = Some(enabled);
        }
        if layer.failure_level.is_some() {
            self.failure_level = layer.failure_level;
        }
        if layer.strict.is_some() {
            self.strict = layer.strict;
        }
        if layer.words_per_minute.is_some() {
            self.words_per_minute = layer.words_per_minute;
        }
        if layer.html_variant.is_some() {
            self.html_variant = layer.html_variant;
        }
        if layer.url_style.is_some() {
            self.url_style = layer.url_style;
        }
        if layer.page_url.is_some() {
            self.page_url = layer.page_url;
        }
        if layer.static_urls.is_some() {
            self.static_urls = layer.static_urls;
        }
        if let Some(bytes) = layer.includes.and_then(|includes| includes.max_total_bytes) {
            self.max_total_include_bytes = Some(bytes);
        }
    }
}

/// Feeds and the sitemap need absolute URLs. Unset, they follow `url`.
fn needs_url(
    enabled: Option<Spanned<bool>>,
    url: Option<&Url>,
    table: &str,
) -> Result<bool, (Option<Range<usize>>, String)> {
    match enabled {
        None => Ok(url.is_some()),
        Some(enabled) if *enabled.get_ref() && url.is_none() => Err((
            Some(enabled.span()),
            format!("`{table}.enabled = true` needs an absolute site `url`"),
        )),
        Some(enabled) => Ok(enabled.into_inner()),
    }
}

fn reserved_attribute(
    attributes: &BTreeMap<Spanned<String>, RawAttribute>,
) -> Result<(), (Range<usize>, String)> {
    for name in attributes.keys() {
        let lower = name.get_ref().to_lowercase();
        if RESERVED_ATTRIBUTES.contains(&lower.as_str()) {
            return Err((
                name.span(),
                format!(
                    "attribute `{}` is set by Asguard and can't be set in `site.toml`",
                    name.get_ref()
                ),
            ));
        }
    }
    Ok(())
}

/// One `-a` value, without its `@`; `spec` is the whole value, for errors.
fn cli_attribute(text: &str, spec: &str) -> Result<(String, Attribute), String> {
    let (name, value) = match text.split_once('=') {
        Some((name, value)) => (name, Attribute::Set(value.to_owned())),
        None => match text.strip_suffix('!').or_else(|| text.strip_prefix('!')) {
            Some(name) => (name, Attribute::Unset),
            None => (text, Attribute::Set(String::new())),
        },
    };
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("`-a {spec}`: the attribute has no name"));
    }
    if RESERVED_ATTRIBUTES.contains(&name.to_lowercase().as_str()) {
        return Err(format!("`-a {spec}`: attribute `{name}` is set by Asguard"));
    }
    Ok((name.to_owned(), value))
}

/// A list of discovery patterns, each checked.
fn patterns(
    list: Option<Vec<Spanned<String>>>,
    setting: &str,
) -> Result<Vec<String>, (Option<Range<usize>>, String)> {
    list.unwrap_or_default()
        .into_iter()
        .map(|pattern| {
            let span = pattern.span();
            let pattern = pattern.into_inner();
            crate::discovery::Pattern::new(&pattern)
                .map(|_| pattern)
                .map_err(|message| (Some(span), format!("`{setting}`: {message}")))
        })
        .collect()
}

/// The `page_url` setting, checked.
fn page_url(pattern: Option<Spanned<String>>) -> Result<String, (Option<Range<usize>>, String)> {
    let Some(pattern) = pattern else {
        return Ok(DEFAULT_PAGE_URL.to_owned());
    };
    let span = pattern.span();
    let pattern = pattern.into_inner();
    Pattern::new(&pattern)
        .map(|_| pattern)
        .map_err(|message| (Some(span), format!("`page_url`: {message}")))
}

/// The `[collections]` tables, checked: names, folders that are in the
/// Content Folder (and exist, when `content_dir` is given) and don't
/// overlap, and permalinks.
fn collections(
    table: Option<Spanned<CollectionTable>>,
    content_dir: Option<&Path>,
) -> Result<BTreeMap<String, Collection>, SettingError> {
    let mut checked: BTreeMap<String, Collection> = BTreeMap::new();
    for (name, raw) in table.map_or_default(Spanned::into_inner) {
        let span = name.span();
        let name = name.into_inner();
        if !valid_profile_name(&name) {
            return Err((
                Some(span),
                format!(
                    "Collection name `{name}` must start with a lowercase letter or digit and use only lowercase letters, digits, `-` and `_`"
                ),
            ));
        }
        let folder_span = raw.folder.span();
        let folder = collection_folder(raw.folder.get_ref()).map_err(|message| {
            (
                Some(folder_span.clone()),
                format!("`collections.{name}.folder`: {message}"),
            )
        })?;
        if let Some(content_dir) = content_dir
            && !content_dir.join(&folder).is_dir()
        {
            return Err((
                Some(folder_span),
                format!(
                    "`collections.{name}.folder`: `{folder}` isn't a folder in the content folder"
                ),
            ));
        }
        for (other, collection) in &checked {
            if Path::new(&folder).starts_with(&collection.folder)
                || Path::new(&collection.folder).starts_with(&folder)
            {
                return Err((
                    Some(folder_span),
                    format!(
                        "the Collections `{other}` (`{}`) and `{name}` (`{folder}`) overlap; a Page can be in only one Collection",
                        collection.folder
                    ),
                ));
            }
        }
        let permalink_span = raw.permalink.span();
        let permalink = raw.permalink.into_inner();
        Pattern::permalink(&permalink).map_err(|message| {
            (
                Some(permalink_span),
                format!("`collections.{name}.permalink`: {message}"),
            )
        })?;
        let collection = Collection {
            folder,
            permalink,
            sort: raw.sort.unwrap_or_default(),
        };
        checked.insert(name, collection);
    }
    Ok(checked)
}

/// A Collection's folder: a path in the Content Folder, such as `posts` or
/// `posts/`, written with `/` and no `.` or `..`.
fn collection_folder(value: &str) -> Result<String, String> {
    let trimmed = value.strip_suffix('/').unwrap_or(value);
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.contains('\\')
        || trimmed
            .split('/')
            .any(|name| name.is_empty() || name == "." || name == "..")
    {
        return Err(format!(
            "`{value}` must be a folder in the content folder, such as `posts`"
        ));
    }
    Ok(trimmed.to_owned())
}

/// `[static_urls]` as written: source paths to URLs.
type StaticUrlTable = BTreeMap<Spanned<String>, Spanned<String>>;

/// A setting's problem: where it is in `site.toml`, and what's wrong.
type SettingError = (Option<Range<usize>>, String);

/// The `[static_urls]` table, checked.
fn static_urls(table: Option<StaticUrlTable>) -> Result<BTreeMap<String, String>, SettingError> {
    table
        .unwrap_or_default()
        .into_iter()
        .map(|(from, to)| {
            let span = from.span().start..to.span().end;
            let (from, to) = (from.into_inner(), to.into_inner());
            check_static_url(&from, &to)
                .map(|()| (from, to))
                .map_err(|message| (Some(span), format!("`static_urls`: {message}")))
        })
        .collect()
}

/// The `timezone` setting, checked against the time zone database.
fn time_zone_name(name: Option<Spanned<String>>) -> Result<String, (Option<Range<usize>>, String)> {
    let Some(name) = name else {
        return Ok(DEFAULT_TIMEZONE.to_owned());
    };
    let span = name.span();
    let name = name.into_inner();
    match jiff::tz::TimeZone::get(&name) {
        Ok(_) => Ok(name),
        Err(err) => Err((
            Some(span),
            format!("`timezone` isn't a known IANA time zone, such as `America/Vancouver`: {err}"),
        )),
    }
}

/// The Content Folder, checked to exist when `site_dir` is given.
fn content_folder(
    content: Option<Spanned<String>>,
    site_dir: Option<&Path>,
) -> Result<PathBuf, (Option<Range<usize>>, String)> {
    let (dir, span) = match content {
        Some(content) => {
            let span = content.span();
            let dir =
                folder_inside(content.get_ref(), "content").map_err(|m| (Some(span.clone()), m))?;
            (dir, Some(span))
        }
        None => (PathBuf::from(DEFAULT_CONTENT_DIR), None),
    };
    match site_dir {
        Some(site_dir) if !site_dir.join(&dir).is_dir() => {
            let mut message = format!("the content folder `{}` doesn't exist", dir.display());
            if span.is_none() {
                message.push_str(". Create it, or set `content` to another folder");
            }
            Err((span, message))
        }
        _ => Ok(dir),
    }
}

/// The Output Folder. It can't be the Site Directory, and it can't hold the
/// Content Folder or be inside it.
fn output_folder(
    output: Option<Spanned<String>>,
    content: &Path,
) -> Result<PathBuf, (Option<Range<usize>>, String)> {
    let without_dots = |path: &Path| -> PathBuf {
        path.components()
            .filter(|part| !matches!(part, std::path::Component::CurDir))
            .collect()
    };
    let (dir, span) = match output {
        Some(output) => {
            let span = output.span();
            let dir =
                folder_inside(output.get_ref(), "output").map_err(|m| (Some(span.clone()), m))?;
            (without_dots(&dir), Some(span))
        }
        None => (PathBuf::from(DEFAULT_OUTPUT_DIR), None),
    };
    let content = without_dots(content);
    if dir.as_os_str().is_empty() {
        return Err((
            span,
            "`output` can't be the site directory itself".to_owned(),
        ));
    }
    if dir.starts_with(&content) || content.starts_with(&dir) {
        let shown = if content.as_os_str().is_empty() {
            Path::new(".")
        } else {
            &content
        };
        return Err((
            span,
            format!(
                "the output folder `{}` can't overlap the content folder `{}`",
                dir.display(),
                shown.display()
            ),
        ));
    }
    Ok(dir)
}

/// The Theme folder. When `site_dir` is given, it must exist, and stay inside
/// the site directory once symlinks are followed.
fn theme_folder(theme: &Spanned<String>, site_dir: Option<&Path>) -> Result<PathBuf, String> {
    let dir = folder_inside(theme.get_ref(), "theme")?;
    let Some(site_dir) = site_dir else {
        return Ok(dir);
    };
    if !site_dir.join(&dir).is_dir() {
        return Err(format!(
            "the theme folder `{}` doesn't exist",
            dir.display()
        ));
    }
    let real = site_dir.join(&dir).canonicalize();
    let root = site_dir.canonicalize();
    match (real, root) {
        (Ok(real), Ok(root)) if !real.starts_with(&root) => Err(format!(
            "the theme folder `{}` leads outside the site directory through a symlink; copy the theme into the site instead",
            dir.display()
        )),
        _ => Ok(dir),
    }
}

/// A folder inside the site directory, written relative to it.
fn folder_inside(value: &str, setting: &str) -> Result<PathBuf, String> {
    let path = Path::new(value);
    let inside = !value.is_empty()
        && path.components().all(|part| {
            matches!(
                part,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        });
    if inside {
        Ok(path.components().collect())
    } else {
        Err(format!(
            "`{setting}` must be a folder inside the site directory, written relative to it, not `{value}`"
        ))
    }
}

fn site_url(value: &str) -> Result<Url, String> {
    let mut url = Url::parse(value).map_err(|err| format!("`url` isn't a valid URL: {err}"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!(
            "`url` must start with `http://` or `https://`, not `{}:`",
            url.scheme()
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("`url` can't have a query or fragment".to_owned());
    }
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    Ok(url)
}

fn valid_profile_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// 1-based line and character column of a byte offset.
fn line_column(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset.min(source.len())];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[line_start..].chars().count() + 1)
}

#[cfg(test)]
mod tests;
