//! The build as a validator (plan v5 §4, issue #15): every xref, image and
//! local link in the Site Model, checked against the Site Model.
//!
//! - **Xrefs** name a published Page and, after `#`, an ID it defines. A
//!   local ID the Page doesn't define must be defined by exactly one other
//!   published Page.
//! - **Images** are checked where the browser fetches them: `src`, resolved
//!   against the Page's URL, must be a published file. An SVG with
//!   `opts=inline` is read by acdc instead, from the Page's folder, so that
//!   file must exist inside the Site Directory.
//! - **Local links**, `link:` targets and image `link=` targets, resolve
//!   against the Page's URL to a published Page or file, or a folder with a
//!   published `index.html`. On a Page, a `#fragment` must be one of its IDs.
//!   Links with a scheme, such as `https:` or `mailto:`, aren't checked.
//!
//! Text that looks like an inline macro acdc doesn't know, such as
//! `pagelist:blog[]`, is a warning (#16).
//!
//! A published Page that links to a Draft that isn't published is an error.
//! Drafts are checked too, but their links to other Drafts aren't errors.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use percent_encoding::percent_decode_str;

use crate::{
    diagnostics::{Diagnostic, Severity},
    discovery::slash_path,
    site::{Image, Location, Page, has_scheme},
    xrefs::{Links, Miss},
};

/// What a local URL names.
#[derive(Clone, Copy, Debug)]
enum Target {
    Page(usize),
    File,
}

/// The checks, with the Site Model indexed by URL.
pub struct Validator<'a> {
    links: &'a Links,
    /// The Site Directory, with symlinks resolved.
    site_dir: PathBuf,
    /// Every published path, percent-decoded: each Page's and Static File's
    /// URL, and `/` followed by its output path.
    urls: HashMap<String, Target>,
}

impl<'a> Validator<'a> {
    /// Index the Site Model in `links`, for a site in `site_dir`.
    #[must_use]
    pub fn new(links: &'a Links, site_dir: &Path) -> Self {
        let model = links.model();
        let mut urls = HashMap::new();
        for file in &model.static_files {
            urls.insert(decode(&file.url), Target::File);
            urls.insert(format!("/{}", slash_path(&file.output)), Target::File);
        }
        for (index, page) in model.pages.iter().enumerate() {
            urls.insert(decode(&page.url), Target::Page(index));
            urls.insert(
                format!("/{}", slash_path(&page.output)),
                Target::Page(index),
            );
        }
        Self {
            links,
            site_dir: site_dir
                .canonicalize()
                .unwrap_or_else(|_| site_dir.to_owned()),
            urls,
        }
    }

    /// Check every Page, and return each one's diagnostics, in the Site
    /// Model's order.
    #[must_use]
    pub fn check_all(&self) -> Vec<Vec<Diagnostic>> {
        self.links
            .model()
            .pages
            .iter()
            .map(|page| self.check(page))
            .collect()
    }

    /// Check one Page's xrefs, images and local links.
    #[must_use]
    pub fn check(&self, page: &Page) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let published = self.links.is_published(page);
        for xref in &page.xrefs {
            if xref.local && (xref.target.is_empty() || page.anchor(&xref.target).is_some()) {
                continue;
            }
            if let Some(diagnostic) = self.xref(&xref.target, xref.local, &xref.location, published)
            {
                out.push(diagnostic);
            }
        }
        for image in &page.images {
            out.extend(self.image(page, image, published));
        }
        for found in &page.unknown_macros {
            out.push(unknown_macro(&found.name, &found.text, &found.location));
        }
        for link in &page.links {
            out.extend(self.url(
                page,
                &link.target,
                &link.target,
                &link.location,
                published,
                false,
            ));
        }
        out
    }

    fn xref(
        &self,
        target: &str,
        local: bool,
        location: &Location,
        published: bool,
    ) -> Option<Diagnostic> {
        let diagnostic = match self.links.lookup(&location.place.file, target, local) {
            Ok(found) if found.fragment.is_empty() || found.anchor.is_some() => return None,
            Ok(found) => Diagnostic::new(
                Severity::Error,
                "broken-anchor",
                format!(
                    "`{}` has no ID `{}`",
                    slash_path(&found.page.source),
                    found.fragment
                ),
            ),
            Err(Miss::Draft(_)) if !published => return None,
            Err(miss) => miss_diagnostic(target, miss),
        };
        Some(placed(diagnostic, location))
    }

    fn image(&self, page: &Page, image: &Image, published: bool) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        if image.embedded {
            out.extend(self.embedded(page, image));
        } else {
            out.extend(self.url(
                page,
                &image.src,
                &image.target,
                &image.location,
                published,
                true,
            ));
        }
        if let Some(link) = &image.link {
            out.extend(self.url(page, link, link, &image.location, published, false));
        }
        out
    }

    /// An SVG acdc reads: from the Page's folder, inside the Site Directory.
    fn embedded(&self, page: &Page, image: &Image) -> Option<Diagnostic> {
        let src = &image.src;
        if has_scheme(src) || src.starts_with("//") {
            return None;
        }
        if src.starts_with('/') {
            return Some(placed(
                Diagnostic::new(
                    Severity::Error,
                    "image-outside-site",
                    format!(
                        "`{src}` would be read from the filesystem's root, not the site, because `opts=inline` reads the file"
                    ),
                )
                .with_advice("write the path relative to the Page's folder"),
                &image.location,
            ));
        }
        let folder = self
            .links
            .content_dir()
            .join(&page.source)
            .parent()
            .map_or_else(PathBuf::new, Path::to_owned);
        let path = folder.join(&*percent_decode_str(src).decode_utf8_lossy());
        let diagnostic = match path.canonicalize() {
            Err(_) => Diagnostic::new(
                Severity::Error,
                "broken-image",
                format!(
                    "`{src}` doesn't exist: with `opts=inline` it's read from the Page's folder, `{}`",
                    slash_path(page.source.parent().unwrap_or(Path::new("")))
                ),
            ),
            Ok(resolved) if !resolved.starts_with(&self.site_dir) => Diagnostic::new(
                Severity::Error,
                "image-outside-site",
                format!("`{src}` is outside the Site Directory, so it isn't read"),
            ),
            Ok(_) => return None,
        };
        Some(placed(diagnostic, &image.location))
    }

    /// A local URL in `page`: a `link:` or `link=` target, or an image's
    /// `src`, which differs from the target written when there's an
    /// `imagesdir`.
    fn url(
        &self,
        page: &Page,
        target: &str,
        written: &str,
        location: &Location,
        published: bool,
        image: bool,
    ) -> Option<Diagnostic> {
        if target.is_empty() || has_scheme(target) || target.starts_with("//") {
            return None;
        }
        let (rest, fragment) = target.split_once('#').unwrap_or((target, ""));
        let path = rest.split_once('?').map_or(rest, |(path, _)| path);
        let found = if path.is_empty() {
            self.urls.get(&decode(&page.url)).copied()
        } else {
            let resolved = resolve(&page.url, path);
            self.find(&resolved)
        };
        let diagnostic = match found {
            None => {
                let resolved = if path.is_empty() {
                    page.url.clone()
                } else {
                    resolve(&page.url, path)
                };
                let code = if image { "broken-image" } else { "broken-link" };
                let message = if resolved == written {
                    format!("nothing is published at `{written}`")
                } else {
                    format!(
                        "nothing is published at `{resolved}`, where `{written}` points from this Page"
                    )
                };
                Diagnostic::new(Severity::Error, code, message)
            }
            Some(Target::File) => return None,
            Some(Target::Page(index)) => {
                let target_page = self.links.model().pages.get(index)?;
                if published && !self.links.is_published(target_page) {
                    Diagnostic::new(
                        Severity::Error,
                        "draft-link",
                        format!(
                            "`{target}` is the Draft `{}`, which isn't published",
                            slash_path(&target_page.source)
                        ),
                    )
                } else if !fragment.is_empty() && target_page.anchor(fragment).is_none() {
                    Diagnostic::new(
                        Severity::Error,
                        "broken-anchor",
                        format!(
                            "`{}` has no ID `{fragment}`",
                            slash_path(&target_page.source)
                        ),
                    )
                } else {
                    return None;
                }
            }
        };
        Some(placed(diagnostic, location))
    }

    /// What's published at the decoded `path`, or at its folder's
    /// `index.html`.
    fn find(&self, path: &str) -> Option<Target> {
        let path = decode(path);
        self.urls.get(&path).copied().or_else(|| {
            let index = if path.ends_with('/') {
                format!("{path}index.html")
            } else {
                format!("{path}/index.html")
            };
            self.urls.get(&index).copied()
        })
    }
}

/// The warning for text that looks like an inline macro acdc doesn't know,
/// or a block macro that isn't on a line of its own.
fn unknown_macro(name: &str, text: &str, location: &Location) -> Diagnostic {
    let block = text.contains("::") && matches!(name, "image" | "video" | "audio" | "toc");
    let diagnostic = if block {
        Diagnostic::new(
            Severity::Warning,
            "unknown-inline-macro",
            format!("`{text}…]` is a block macro inside a paragraph, so it's shown as text"),
        )
        .with_advice(
            "put it on a line of its own, after a blank line, a block title or block attributes. A block title has to fit on one line",
        )
    } else {
        Diagnostic::new(
            Severity::Warning,
            "unknown-inline-macro",
            format!("`{text}…]` looks like an inline macro, but acdc has no `{name}` macro, so it's shown as text"),
        )
        .with_advice(format!(
            "check the name for a typo, or write `+{text}…]+` to show it as text"
        ))
    };
    placed(diagnostic, location)
}

/// The diagnostic for an xref that doesn't resolve.
fn miss_diagnostic(target: &str, miss: Miss) -> Diagnostic {
    match miss {
        Miss::NoPage(source) => Diagnostic::new(
            Severity::Error,
            "broken-xref",
            format!(
                "`{target}` names `{}`, which isn't a Page",
                slash_path(&source)
            ),
        ),
        Miss::Outside(target) => Diagnostic::new(
            Severity::Error,
            "broken-xref",
            format!("`{target}` is outside the Content Folder"),
        ),
        Miss::Draft(source) => Diagnostic::new(
            Severity::Error,
            "draft-link",
            format!(
                "`{target}` is the Draft `{}`, which isn't published",
                slash_path(&source)
            ),
        ),
        Miss::NoId(id) => Diagnostic::new(
            Severity::Error,
            "broken-xref",
            format!("no Page defines the ID `{id}`"),
        ),
        Miss::Ambiguous(id, pages) => {
            let names: Vec<String> = pages
                .iter()
                .map(|page| format!("`{}`", slash_path(page)))
                .collect();
            let first = pages
                .first()
                .map_or_else(String::new, |page| slash_path(page));
            Diagnostic::new(
                Severity::Error,
                "ambiguous-xref",
                format!(
                    "the ID `{id}` is defined on more than one Page: {}",
                    names.join(", ")
                ),
            )
            .with_advice(format!("name the Page, such as `xref:{first}#{id}[]`"))
        }
    }
}

/// `diagnostic` at `location`.
fn placed(mut diagnostic: Diagnostic, location: &Location) -> Diagnostic {
    diagnostic.place = Some(location.place.clone());
    diagnostic.included_from.clone_from(&location.included_from);
    diagnostic
}

/// `path` resolved against the URL `base`, as a browser would, without `.`
/// and `..` segments.
fn resolve(base: &str, path: &str) -> String {
    let joined = if path.starts_with('/') {
        path.to_owned()
    } else {
        let folder = base.rfind('/').map_or("/", |end| &base[..=end]);
        format!("{folder}{path}")
    };
    let mut segments: Vec<&str> = Vec::new();
    let parts: Vec<&str> = joined.split('/').collect();
    let last = parts.len().saturating_sub(1);
    for (index, segment) in parts.iter().enumerate() {
        match *segment {
            "." => {
                if index == last {
                    segments.push("");
                }
            }
            ".." => {
                if segments.len() > 1 {
                    segments.pop();
                }
                if index == last {
                    segments.push("");
                }
            }
            other => segments.push(other),
        }
    }
    let resolved = segments.join("/");
    if resolved.starts_with('/') {
        resolved
    } else {
        format!("/{resolved}")
    }
}

/// `url` percent-decoded.
fn decode(url: &str) -> String {
    percent_decode_str(url).decode_utf8_lossy().into_owned()
}

#[cfg(test)]
mod tests;
