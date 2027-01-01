//! Output URLs for Pages and Static Files (plan v5 §4 "URLs, redirects and
//! aliases", issue #13).
//!
//! A URL is root-relative and percent-encoded, such as `/pages/stats.html`.
//! Its output path is the file it's written to in the Output Folder, not
//! encoded: `/guide/` is `guide/index.html`.
//!
//! - **Pages** in a Collection use its `permalink`, which can also use the
//!   Page's date as `{year}`, `{month}` and `{day}`, and `{collection}`
//!   (see [`crate::collections`]). Other Pages use `page_url`,
//!   `/{folder}/{slug}` by default. `url_style` decides how a URL with no explicit ending ends:
//!   `indexify` gives `/guide/install/`, `html` gives `/guide/install.html`,
//!   and `drop` gives `/guide/install`, written to `guide/install.html`. A
//!   pattern ending in `/` or in a file extension keeps its ending. A URL
//!   whose last segment is `index` is its folder's URL in every style.
//! - **Static Files** keep their path, unless `[static_urls]` remaps the
//!   file or a folder above it. The most specific entry wins.
//!
//! If you change how URLs work, run `tools/diagrams/url_styles.py` to redraw
//! the diagrams in `docs/images/url-style-*.svg`.

use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
};

use jiff::civil::Date;
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use serde::{Deserialize, Serialize};

use crate::{collections::Collection, discovery::slash_path, meta::PageMeta};

/// The default `page_url`.
pub const DEFAULT_PAGE_URL: &str = "/{folder}/{slug}";

/// Placeholders only a Collection's `permalink` can use.
const COLLECTION_PLACEHOLDERS: [&str; 4] = ["year", "month", "day", "collection"];

/// Placeholders that need the Page's date.
const DATE_PLACEHOLDERS: [&str; 3] = ["year", "month", "day"];

/// How a URL with no explicit ending ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UrlStyle {
    /// `/guide/install/`, written to `guide/install/index.html`.
    #[default]
    Indexify,
    /// `/guide/install.html`.
    Html,
    /// `/guide/install`, written to `guide/install.html`. The server must
    /// map one to the other.
    Drop,
}

/// A URL and the file it's written to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Url {
    /// Root-relative and percent-encoded, as it goes in an `href`.
    pub href: String,
    /// The file in the Output Folder.
    pub output: PathBuf,
}

/// A `page_url` or `permalink` pattern, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    parts: Vec<Part>,
}

/// What a pattern's placeholders are filled from, besides the Page's
/// metadata.
struct Context<'a> {
    /// The setting the pattern comes from, for errors.
    setting: &'a str,
    /// `{folder}`.
    folder: String,
    /// `{collection}`.
    collection: Option<&'a str>,
}

/// Why a Page has no URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageUrlError {
    /// Its Collection's `permalink` uses the date, and the Page has none.
    Undated {
        /// The Collection.
        collection: String,
    },
    /// A placeholder the Page doesn't set, or a bad URL.
    Invalid(String),
}

impl fmt::Display for PageUrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undated { collection } => write!(
                f,
                "the `{collection}` Collection's `permalink` uses the date, and this Page has none"
            ),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Placeholder(String),
}

impl Pattern {
    /// Check a `page_url` pattern.
    ///
    /// # Errors
    ///
    /// Returns what's wrong with it.
    pub fn new(pattern: &str) -> Result<Self, String> {
        Self::parse(pattern, false)
    }

    /// Check a Collection's `permalink`, which can also use `{year}`,
    /// `{month}`, `{day}` and `{collection}`.
    ///
    /// # Errors
    ///
    /// Returns what's wrong with it.
    pub fn permalink(pattern: &str) -> Result<Self, String> {
        Self::parse(pattern, true)
    }

    /// Whether it uses the Page's date.
    #[must_use]
    pub fn is_dated(&self) -> bool {
        self.parts.iter().any(
            |part| matches!(part, Part::Placeholder(name) if DATE_PLACEHOLDERS.contains(&name.as_str())),
        )
    }

    fn parse(pattern: &str, in_collection: bool) -> Result<Self, String> {
        if !pattern.starts_with('/') {
            return Err(format!("`{pattern}` must start with `/`"));
        }
        let mut parts = Vec::new();
        let mut rest = pattern;
        while let Some(open) = rest.find(['{', '}']) {
            if rest[open..].starts_with('}') {
                return Err(format!("`{pattern}` has a `}}` with no `{{`"));
            }
            if open > 0 {
                parts.push(Part::Text(rest[..open].to_owned()));
            }
            let Some(close) = rest[open..].find('}') else {
                return Err(format!("`{pattern}` has a `{{` with no `}}`"));
            };
            let name = &rest[open + 1..open + close];
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(format!(
                    "`{{{name}}}` in `{pattern}` isn't a placeholder: use letters, digits, `-` and `_`"
                ));
            }
            let name = name.to_ascii_lowercase();
            if !in_collection && COLLECTION_PLACEHOLDERS.contains(&name.as_str()) {
                return Err(format!(
                    "`{{{name}}}` only works in a Collection's `permalink`"
                ));
            }
            parts.push(Part::Placeholder(name));
            rest = &rest[open + close + 1..];
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_owned()));
        }
        Ok(Self { parts })
    }

    /// A Page's URL path, not yet encoded or styled. A date placeholder
    /// with no date was ruled out by the caller.
    fn expand(&self, meta: &PageMeta, context: &Context<'_>) -> Result<String, String> {
        let mut path = String::new();
        for part in &self.parts {
            match part {
                Part::Text(text) => path.push_str(text),
                Part::Placeholder(name) => path.push_str(&placeholder(name, meta, context)?),
            }
        }
        Ok(path)
    }
}

fn placeholder(name: &str, meta: &PageMeta, context: &Context<'_>) -> Result<String, String> {
    let date = |format: fn(Date) -> String| meta.url_date.map_or_default(format);
    match name {
        "slug" => Ok(meta.slug.clone()),
        "folder" => Ok(context.folder.clone()),
        "collection" => Ok(context.collection.unwrap_or_default().to_owned()),
        "year" => Ok(date(|date| format!("{:04}", date.year()))),
        "month" => Ok(date(|date| format!("{:02}", date.month()))),
        "day" => Ok(date(|date| format!("{:02}", date.day()))),
        _ => meta.attributes.get(name).cloned().ok_or_else(|| {
            format!(
                "`{}` uses `{{{name}}}`, but this Page doesn't set `:page-{name}:`",
                context.setting
            )
        }),
    }
}

/// A Collection's folder and its checked `permalink`.
#[derive(Clone, Debug)]
struct CollectionRule {
    folder: PathBuf,
    permalink: Pattern,
}

/// The URL rules from `site.toml`.
#[derive(Clone, Debug)]
pub struct UrlRules {
    style: UrlStyle,
    page_url: Pattern,
    /// Each Collection's rule, by name.
    collections: BTreeMap<String, CollectionRule>,
    /// `[static_urls]`, longest key first, so the most specific wins.
    static_urls: Vec<(String, String)>,
}

impl UrlRules {
    /// The rules, from settings already checked when `site.toml` was loaded.
    ///
    /// # Errors
    ///
    /// Returns what's wrong with `page_url` or a `permalink`.
    pub fn new(
        style: UrlStyle,
        page_url: &str,
        static_urls: &BTreeMap<String, String>,
        collections: &BTreeMap<String, Collection>,
    ) -> Result<Self, String> {
        let mut static_urls: Vec<(String, String)> = static_urls
            .iter()
            .map(|(from, to)| (from.clone(), to.clone()))
            .collect();
        static_urls.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        let collections = collections
            .iter()
            .map(|(name, collection)| {
                let permalink = Pattern::permalink(&collection.permalink)
                    .map_err(|message| format!("`collections.{name}.permalink`: {message}"))?;
                let folder = PathBuf::from(&collection.folder);
                Ok((name.clone(), CollectionRule { folder, permalink }))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            style,
            page_url: Pattern::new(page_url).map_err(|message| format!("`page_url`: {message}"))?,
            collections,
            static_urls,
        })
    }

    /// A Page's URL: from its Collection's `permalink`, or else from
    /// `page_url`. In a Collection, `{folder}` is the folder below the
    /// Collection's.
    ///
    /// # Errors
    ///
    /// Returns why there's none: no date for a dated `permalink`, a
    /// placeholder the Page doesn't set, or a URL with an empty, `.` or `..`
    /// segment.
    pub fn page(&self, source: &Path, meta: &PageMeta) -> Result<Url, PageUrlError> {
        let parent = source.parent().unwrap_or(Path::new(""));
        let rule = meta
            .collection
            .as_deref()
            .and_then(|name| Some((name, self.collections.get(name)?)));
        let (pattern, context) = if let Some((name, rule)) = rule {
            if rule.permalink.is_dated() && meta.url_date.is_none() {
                return Err(PageUrlError::Undated {
                    collection: name.to_owned(),
                });
            }
            let below = parent.strip_prefix(&rule.folder).unwrap_or(parent);
            let context = Context {
                setting: "permalink",
                folder: slash_path(below),
                collection: Some(name),
            };
            (&rule.permalink, context)
        } else {
            let context = Context {
                setting: "page_url",
                folder: slash_path(parent),
                collection: None,
            };
            (&self.page_url, context)
        };
        let path = pattern
            .expand(meta, &context)
            .map_err(PageUrlError::Invalid)?;
        let path = collapse_slashes(&path);
        check_segments(&path).map_err(PageUrlError::Invalid)?;
        Ok(styled(&path, self.style))
    }

    /// A Static File's URL: its path, unless `[static_urls]` remaps it. The
    /// second value is the `[static_urls]` key used.
    #[must_use]
    pub fn static_file(&self, source: &Path) -> (Url, Option<&str>) {
        let path = slash_path(source);
        for (from, to) in &self.static_urls {
            if let Some(rest) = from.strip_suffix('/').and_then(|folder| {
                path.strip_prefix(folder)
                    .and_then(|rest| rest.strip_prefix('/'))
            }) {
                return (file_url(&format!("{to}{rest}")), Some(from));
            }
            if *from == path {
                return (file_url(to), Some(from));
            }
        }
        (file_url(&format!("/{path}")), None)
    }

    /// The `[static_urls]` keys, for reporting the unused ones.
    pub fn static_url_keys(&self) -> impl Iterator<Item = &str> {
        self.static_urls.iter().map(|(from, _)| from.as_str())
    }
}

/// Check a `[static_urls]` entry.
///
/// # Errors
///
/// Returns what's wrong with it.
pub fn check_static_url(from: &str, to: &str) -> Result<(), String> {
    if from.is_empty() || from.starts_with('/') || from.split('/').any(|s| s == "." || s == "..") {
        return Err(format!(
            "`{from}` must be a path in the Content Folder, such as `extras/robots.txt` or `extras/`"
        ));
    }
    if !to.starts_with('/') {
        return Err(format!("`{to}` must start with `/`"));
    }
    if from.ends_with('/') != to.ends_with('/') {
        return Err(format!(
            "`{from}` and `{to}` must both end in `/` (a folder) or neither (a file)"
        ));
    }
    let path = collapse_slashes(to);
    if path != "/" {
        check_segments(path.trim_end_matches('/'))?;
    }
    Ok(())
}

/// A file's URL: the path as it is, written to the same path.
#[must_use]
pub fn file_url(path: &str) -> Url {
    let path = collapse_slashes(path);
    Url {
        href: encode(&path),
        output: PathBuf::from(path.trim_start_matches('/')),
    }
}

/// A Page's URL in `style`.
fn styled(path: &str, style: UrlStyle) -> Url {
    // `…/index` is its folder's URL.
    let path = match path.strip_suffix("/index") {
        Some(folder) => format!("{folder}/"),
        None => path.to_owned(),
    };
    let last = path.rsplit('/').next().unwrap_or_default();
    let (href, output) = if path.ends_with('/') {
        (path.clone(), format!("{path}index.html"))
    } else if last.contains('.') {
        (path.clone(), path.clone())
    } else {
        match style {
            UrlStyle::Indexify => (format!("{path}/"), format!("{path}/index.html")),
            UrlStyle::Html => (format!("{path}.html"), format!("{path}.html")),
            UrlStyle::Drop => (path.clone(), format!("{path}.html")),
        }
    };
    Url {
        href: encode(&href),
        output: PathBuf::from(output.trim_start_matches('/')),
    }
}

/// `//` becomes `/`, so an empty `{folder}` leaves no gap.
fn collapse_slashes(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        if !(c == '/' && out.ends_with('/')) {
            out.push(c);
        }
    }
    out
}

fn check_segments(path: &str) -> Result<(), String> {
    let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let last = segments.len() - 1;
    for (index, segment) in segments.iter().enumerate() {
        if *segment == "." || *segment == ".." || (segment.is_empty() && index != last) {
            return Err(format!(
                "the URL `{path}` has an empty, `.` or `..` segment"
            ));
        }
    }
    if path == "/" || path.is_empty() {
        return Err("the URL is empty".to_owned());
    }
    Ok(())
}

/// What's percent-encoded in a URL path: controls, space, and the
/// characters that would end or confuse a path. Non-ASCII is always
/// encoded.
const PATH: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

fn encode(path: &str) -> String {
    utf8_percent_encode(path, PATH).to_string()
}

#[cfg(test)]
mod tests;
