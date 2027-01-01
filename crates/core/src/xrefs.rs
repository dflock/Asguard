//! Resolving xrefs to the URL of the Page they point at (plan v5 §4
//! "Cross-page xrefs", issue #14).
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
//!   Page that defines it, if exactly one does.
//! - Empty link text gets the target's reftext, then its title. acdc keeps
//!   the author's text when there is some.
//!
//! A target that doesn't resolve, or is a Draft that isn't published, is left
//! to acdc's default rendering. Validation reports it (#15).

use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use crate::{
    discovery::ASCIIDOC_EXTENSIONS,
    site::{AnchorKind, Page, SiteModel},
};

/// What an xref resolved to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolution {
    /// The target's URL, with the fragment when it names an anchor.
    pub url: String,
    /// Text for the link when the author gave none.
    pub text: Option<String>,
}

/// The Site Model, indexed for resolving xrefs while rendering.
#[derive(Debug)]
pub struct Links {
    model: Arc<SiteModel>,
    content_dir: PathBuf,
    publish_drafts: bool,
    /// Each ID a published Page defines, and that Page's index, or `None`
    /// when more than one does.
    ids: HashMap<String, Option<usize>>,
}

impl Links {
    /// Index `model`, whose Page sources are relative to `content_dir`. Only
    /// published Pages are targets: Drafts too when `publish_drafts` is on.
    #[must_use]
    pub fn new(model: Arc<SiteModel>, content_dir: &Path, publish_drafts: bool) -> Self {
        let mut ids: HashMap<String, Option<usize>> = HashMap::new();
        for (index, page) in model.pages.iter().enumerate() {
            if page.meta.draft && !publish_drafts {
                continue;
            }
            for anchor in &page.anchors {
                ids.entry(anchor.id.clone())
                    .and_modify(|found| *found = None)
                    .or_insert(Some(index));
            }
        }
        Self {
            model,
            content_dir: std::path::absolute(content_dir)
                .ok()
                .and_then(|dir| normalize(&dir))
                .unwrap_or_else(|| content_dir.to_owned()),
            publish_drafts,
            ids,
        }
    }

    /// The Site Model.
    #[must_use]
    pub fn model(&self) -> &Arc<SiteModel> {
        &self.model
    }

    /// Resolve `target`, written in the Page `page` (a source path in the
    /// Content Folder), or in the file its `include_chain` leads to. `local`
    /// is whether acdc treats the target as an ID in the same Page; acdc asks
    /// only about local IDs the Page doesn't define.
    #[must_use]
    pub fn resolve<'a>(
        &self,
        page: &Path,
        include_chain: impl IntoIterator<Item = &'a str>,
        target: &str,
        local: bool,
    ) -> Option<Resolution> {
        if local {
            if let Some(path) = target.strip_suffix(".adoc").filter(|path| !path.is_empty()) {
                return self.resolve_file(page, include_chain, &format!("{path}.adoc"), "");
            }
            return self.resolve_id(target);
        }
        let (path, fragment) = target.split_once('#').unwrap_or((target, ""));
        if path.is_empty() {
            return None;
        }
        self.resolve_file(page, include_chain, path, fragment)
    }

    fn resolve_file<'a>(
        &self,
        page: &Path,
        include_chain: impl IntoIterator<Item = &'a str>,
        path: &str,
        fragment: &str,
    ) -> Option<Resolution> {
        let mut file = self.content_dir.join(page);
        for include in include_chain {
            file = normalize(&file.parent()?.join(include))?;
        }
        let target = normalize(&file.parent()?.join(path))?;
        let source = target.strip_prefix(&self.content_dir).ok()?;
        let page = self.published(source).or_else(|| {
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
                self.published(Path::new(&name))
            })
        })?;
        Some(link(page, fragment))
    }

    fn resolve_id(&self, id: &str) -> Option<Resolution> {
        let index = (*self.ids.get(id)?)?;
        Some(link(self.model.pages.get(index)?, id))
    }

    fn published(&self, source: &Path) -> Option<&Page> {
        self.model
            .page(source)
            .filter(|page| self.publish_drafts || !page.meta.draft)
    }
}

/// A link to `page`, or to its anchor `fragment`.
fn link(page: &Page, fragment: &str) -> Resolution {
    let anchor = (!fragment.is_empty())
        .then(|| page.anchor(fragment))
        .flatten();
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
        // An anchor the Page doesn't define: still link to it (#15 reports it).
        None => Resolution {
            url: format!("{}#{fragment}", page.url),
            text: None,
        },
    }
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
