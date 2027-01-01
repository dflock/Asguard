//! Resolving xrefs to the URL of the Page they point at (plan v5 §4
//! "Cross-page xrefs", issue #14), and saying why one doesn't resolve (#15).
//!
//! A relative target is resolved against the file the xref is written in:
//! the Page, or the Partial it's in. So a Partial that Pages in different
//! folders include links to the same place from all of them. The result is
//! looked up in the Site Model, and the xref gets that Page's URL.
//!
//! - `other.adoc`, `other.adoc#id`, `other#id` and `other#` name a Page.
//!   `<<other.adoc>>`, which acdc treats as a local ID, does too, as in
//!   Asciidoctor.
//! - A local ID the Page doesn't define, such as `<<knuth84>>`, links to the
//!   Page that defines it, if exactly one published Page does.
//! - Empty link text gets the target's reftext, then its title. acdc keeps
//!   the author's text when there is some.
//!
//! A target that doesn't resolve, or is a Draft that isn't published, is left
//! to acdc's default rendering, and validation reports it.

use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use crate::{
    discovery::ASCIIDOC_EXTENSIONS,
    site::{Anchor, AnchorKind, Page, SiteModel},
};

/// What an xref resolved to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolution {
    /// The target's URL, with the fragment when it names an anchor.
    pub url: String,
    /// Text for the link when the author gave none.
    pub text: Option<String>,
}

/// The Page an xref names, and the anchor in it.
#[derive(Clone, Copy, Debug)]
pub struct Found<'a> {
    pub page: &'a Page,
    /// The fragment after `#`, or the local ID; empty for the whole Page.
    pub fragment: &'a str,
    /// The anchor `fragment` names, when the Page defines it.
    pub anchor: Option<&'a Anchor>,
}

/// Why an xref doesn't resolve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Miss {
    /// No Page has this source path, relative to the Content Folder.
    NoPage(PathBuf),
    /// The target is outside the Content Folder.
    Outside(String),
    /// The target is a Draft, and Drafts aren't published.
    Draft(PathBuf),
    /// No Page defines this local ID.
    NoId(String),
    /// More than one published Page defines this local ID.
    Ambiguous(String, Vec<PathBuf>),
}

/// The Site Model, indexed for resolving xrefs.
#[derive(Debug)]
pub struct Links {
    model: Arc<SiteModel>,
    content_dir: PathBuf,
    publish_drafts: bool,
    /// The Pages defining each ID, by index.
    ids: HashMap<String, Vec<usize>>,
}

impl Links {
    /// Index `model`, whose Page sources are relative to `content_dir`. Only
    /// published Pages are targets: Drafts too when `publish_drafts` is on.
    #[must_use]
    pub fn new(model: Arc<SiteModel>, content_dir: &Path, publish_drafts: bool) -> Self {
        let mut ids: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, page) in model.pages.iter().enumerate() {
            for anchor in &page.anchors {
                ids.entry(anchor.id.clone()).or_default().push(index);
            }
        }
        Self {
            model,
            content_dir: absolute(content_dir),
            publish_drafts,
            ids,
        }
    }

    /// The Site Model.
    #[must_use]
    pub fn model(&self) -> &Arc<SiteModel> {
        &self.model
    }

    /// The Content Folder, absolute.
    #[must_use]
    pub fn content_dir(&self) -> &Path {
        &self.content_dir
    }

    /// Whether `page` is published in this build.
    #[must_use]
    pub fn is_published(&self, page: &Page) -> bool {
        self.publish_drafts || !page.meta.draft
    }

    /// Resolve `target`, written in the Page `page` (a source path in the
    /// Content Folder), or in the file its `include_chain` leads to, for
    /// rendering. `local` is whether acdc treats the target as an ID in the
    /// same Page; acdc asks only about local IDs the Page doesn't define.
    #[must_use]
    pub fn resolve<'a>(
        &self,
        page: &Path,
        include_chain: impl IntoIterator<Item = &'a str>,
        target: &str,
        local: bool,
    ) -> Option<Resolution> {
        let mut file = self.content_dir.join(page);
        for include in include_chain {
            file = normalize(&file.parent()?.join(include))?;
        }
        self.lookup(&file, target, local).ok().map(link)
    }

    /// Look up `target`, written in `file`, the Page or Partial it's in.
    ///
    /// # Errors
    ///
    /// Returns why it doesn't name a published Page.
    pub fn lookup<'a>(
        &'a self,
        file: &Path,
        target: &'a str,
        local: bool,
    ) -> Result<Found<'a>, Miss> {
        if local {
            if let Some(path) = target.strip_suffix(".adoc").filter(|path| !path.is_empty()) {
                return self.lookup_file(file, &format!("{path}.adoc"), "", target);
            }
            return self.lookup_id(target);
        }
        let (path, fragment) = target.split_once('#').unwrap_or((target, ""));
        self.lookup_file(file, path, fragment, target)
    }

    fn lookup_file<'a>(
        &'a self,
        file: &Path,
        path: &str,
        fragment: &'a str,
        target: &str,
    ) -> Result<Found<'a>, Miss> {
        let outside = || Miss::Outside(target.to_owned());
        let file = absolute(file);
        let joined =
            normalize(&file.parent().ok_or_else(outside)?.join(path)).ok_or_else(outside)?;
        let source = joined
            .strip_prefix(&self.content_dir)
            .map_err(|_| outside())?;
        let page = self.model.page(source).or_else(|| {
            let has_extension = source
                .extension()
                .is_some_and(|ext| ASCIIDOC_EXTENSIONS.iter().any(|known| ext == *known));
            if has_extension {
                return None;
            }
            ASCIIDOC_EXTENSIONS.iter().find_map(|ext| {
                let mut name = source.as_os_str().to_owned();
                name.push(".");
                name.push(ext);
                self.model.page(Path::new(&name))
            })
        });
        let Some(page) = page else {
            return Err(Miss::NoPage(source.to_owned()));
        };
        if !self.is_published(page) {
            return Err(Miss::Draft(page.source.clone()));
        }
        Ok(Found {
            page,
            fragment,
            anchor: (!fragment.is_empty())
                .then(|| page.anchor(fragment))
                .flatten(),
        })
    }

    fn lookup_id<'a>(&'a self, id: &'a str) -> Result<Found<'a>, Miss> {
        let defining = self.ids.get(id).map_or(&[][..], Vec::as_slice);
        let pages = |published: bool| {
            defining
                .iter()
                .filter_map(|index| self.model.pages.get(*index))
                .filter(move |page| self.is_published(page) == published)
        };
        let mut published = pages(true);
        match (published.next(), published.next()) {
            (Some(page), None) => Ok(Found {
                page,
                fragment: id,
                anchor: page.anchor(id),
            }),
            (Some(_), Some(_)) => Err(Miss::Ambiguous(
                id.to_owned(),
                pages(true).map(|page| page.source.clone()).collect(),
            )),
            (None, _) => Err(pages(false).next().map_or_else(
                || Miss::NoId(id.to_owned()),
                |page| Miss::Draft(page.source.clone()),
            )),
        }
    }
}

/// A link to the Page `found` names, or to its anchor.
fn link(found: Found<'_>) -> Resolution {
    let Found {
        page,
        fragment,
        anchor,
    } = found;
    let page_text = || {
        page.anchors
            .iter()
            .find(|anchor| anchor.kind == AnchorKind::Document)
            .and_then(|anchor| anchor.reftext.clone())
            .or_else(|| page.meta.title.clone())
    };
    match anchor {
        Some(anchor) if anchor.kind == AnchorKind::Document => Resolution {
            url: page.url.clone(),
            text: anchor.reftext.clone().or_else(page_text),
        },
        Some(anchor) => Resolution {
            url: format!("{}#{fragment}", page.url),
            text: anchor.reftext.clone().or_else(|| anchor.title.clone()),
        },
        None if fragment.is_empty() => Resolution {
            url: page.url.clone(),
            text: page_text(),
        },
        // An anchor the Page doesn't define: still link to it. Validation
        // reports it.
        None => Resolution {
            url: format!("{}#{fragment}", page.url),
            text: None,
        },
    }
}

/// `path` made absolute, without `.` and `..`.
fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path)
        .ok()
        .and_then(|path| normalize(&path))
        .unwrap_or_else(|| path.to_owned())
}

/// Remove `.` and `..` without touching the filesystem. `None` when `..`
/// goes above the root.
fn normalize(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    Some(out)
}
