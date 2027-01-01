//! Output URLs for Pages and Static Files (plan v5 §4 "URLs, redirects and
//! aliases", issue #13).
//!
//! A URL is root-relative and percent-encoded, such as `/pages/stats.html`.
//! Its output path is the file it's written to in the Output Folder, not
//! encoded: `/guide/` is `guide/index.html`.
//!
//! - **Pages** outside a Collection use `page_url`, `/{folder}/{slug}` by
//!   default. `url_style` decides how a URL with no explicit ending ends:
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
    path::{Path, PathBuf},
};

use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use serde::{Deserialize, Serialize};

use crate::{discovery::slash_path, meta::PageMeta};

/// The default `page_url`.
pub const DEFAULT_PAGE_URL: &str = "/{folder}/{slug}";

/// Placeholders that belong to Collections' dated permalinks (#19).
const COLLECTION_PLACEHOLDERS: [&str; 4] = ["year", "month", "day", "collection"];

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

/// A `page_url` pattern, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Placeholder(String),
}

impl Pattern {
    /// Check a pattern.
    ///
    /// # Errors
    ///
    /// Returns what's wrong with it, for the `page_url` setting.
    pub fn new(pattern: &str) -> Result<Self, String> {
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
            if COLLECTION_PLACEHOLDERS.contains(&name) {
                return Err(format!(
                    "`{{{name}}}` is for a Collection's permalink, which Asguard doesn't support yet"
                ));
            }
            parts.push(Part::Placeholder(name.to_ascii_lowercase()));
            rest = &rest[open + close + 1..];
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_owned()));
        }
        Ok(Self { parts })
    }

    /// A Page's URL path, not yet encoded or styled.
    fn expand(&self, source: &Path, meta: &PageMeta) -> Result<String, String> {
        let mut path = String::new();
        for part in &self.parts {
            match part {
                Part::Text(text) => path.push_str(text),
                Part::Placeholder(name) => path.push_str(&placeholder(name, source, meta)?),
            }
        }
        Ok(path)
    }
}

fn placeholder(name: &str, source: &Path, meta: &PageMeta) -> Result<String, String> {
    match name {
        "slug" => Ok(meta.slug.clone()),
        "folder" => Ok(slash_path(source.parent().unwrap_or(Path::new("")))),
        _ => meta.attributes.get(name).cloned().ok_or_else(|| {
            format!("`page_url` uses `{{{name}}}`, but this Page doesn't set `:page-{name}:`")
        }),
    }
}

/// The URL rules from `site.toml`.
#[derive(Clone, Debug)]
pub struct UrlRules {
    style: UrlStyle,
    page_url: Pattern,
    /// `[static_urls]`, longest key first, so the most specific wins.
    static_urls: Vec<(String, String)>,
}

impl UrlRules {
    /// The rules, from settings already checked when `site.toml` was loaded.
    ///
    /// # Errors
    ///
    /// Returns what's wrong with `page_url`.
    pub fn new(
        style: UrlStyle,
        page_url: &str,
        static_urls: &BTreeMap<String, String>,
    ) -> Result<Self, String> {
        let mut static_urls: Vec<(String, String)> = static_urls
            .iter()
            .map(|(from, to)| (from.clone(), to.clone()))
            .collect();
        static_urls.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        Ok(Self {
            style,
            page_url: Pattern::new(page_url)?,
            static_urls,
        })
    }

    /// A Page's URL, from `page_url`.
    ///
    /// # Errors
    ///
    /// Returns why there's none: a placeholder the Page doesn't set, or a
    /// URL with an empty, `.` or `..` segment.
    pub fn page(&self, source: &Path, meta: &PageMeta) -> Result<Url, String> {
        let path = self.page_url.expand(source, meta)?;
        let path = collapse_slashes(&path);
        check_segments(&path)?;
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
