//! Tags and Categories (plan v5 §0 "URLs and redirects", issue #21).
//!
//! Both are Taxonomies: each value is identified by its slug, so `Rust` and
//! `rust` are one Tag. A value's display name is its most common spelling,
//! counted over every Page, Drafts included, and a Page that spells it
//! differently gets a `taxonomy-spelling` warning.
//!
//! Slugs come from the `slug` crate, after character references are
//! decoded. That gives Pelican's slug for every Tag and Category on the
//! author's site (S3, `spike/RESULTS.md` §16), and its own, less surprising
//! slug for new values: `Node.js` is `node-js`.

use std::{collections::BTreeMap, path::PathBuf};

use serde::Serialize;

use crate::{
    diagnostics::{Diagnostic, Severity},
    site::Page,
};

/// A value's slug: character references decoded, then `slug::slugify`.
/// Empty when the value has no letters or digits.
#[must_use]
pub fn slugify(value: &str) -> String {
    slug::slugify(html_escape::decode_html_entities(value))
}

/// `:page-tags:` split as Pelican splits it: on `;` if the value has one,
/// otherwise on `,`. Items are trimmed and empty ones dropped.
#[must_use]
pub fn split_tags(value: &str) -> Vec<String> {
    let separator = if value.contains(';') { ';' } else { ',' };
    value
        .split(separator)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// One Tag or Category.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Term {
    /// Its display name: the most common spelling.
    pub name: String,
    /// The Pages that have it, by source, Drafts included, in path order.
    pub pages: Vec<PathBuf>,
}

/// A Taxonomy's values, by slug.
pub type Terms = BTreeMap<String, Term>;

/// A `taxonomy-spelling` warning for the Page at `page`, an index into the
/// Pages given to [`index`]. `entry` is the attribute to point at.
pub struct Spelling {
    pub page: usize,
    pub entry: &'static str,
    pub diagnostic: Diagnostic,
}

/// Gather the Tags and Categories of `pages`, which are in path order, and
/// give each Page the display names of its own. Returns the Tags, the
/// Categories and the spelling warnings.
pub fn index(pages: &mut [Page]) -> (Terms, Terms, Vec<Spelling>) {
    let mut spellings = Vec::new();
    let tags = gather(
        pages,
        |page| {
            page.meta
                .written_tags
                .iter()
                .zip(&page.meta.tag_slugs)
                .map(|(name, slug)| (name.clone(), slug.clone()))
                .collect()
        },
        "Tag",
        |page| {
            if page.meta.attributes.contains_key("tags") {
                "page-tags"
            } else {
                "keywords"
            }
        },
        &mut spellings,
    );
    let categories = gather(
        pages,
        |page| {
            page.meta
                .written_category
                .iter()
                .zip(&page.meta.category_slug)
                .map(|(name, slug)| (name.clone(), slug.clone()))
                .collect()
        },
        "Category",
        |_| "page-category",
        &mut spellings,
    );
    for page in pages.iter_mut() {
        let meta = &mut page.meta;
        meta.tags = meta
            .tag_slugs
            .iter()
            .filter_map(|slug| tags.get(slug).map(|term| term.name.clone()))
            .collect();
        meta.category = meta
            .category_slug
            .as_ref()
            .and_then(|slug| categories.get(slug))
            .map(|term| term.name.clone());
    }
    spellings.sort_by_key(|spelling| spelling.page);
    (tags, categories, spellings)
}

/// One Taxonomy's values from `values`, each Page's `(spelling, slug)`
/// pairs, with a warning for each Page that spells a value differently
/// from its display name.
fn gather(
    pages: &[Page],
    values: impl Fn(&Page) -> Vec<(String, String)>,
    kind: &str,
    entry: impl Fn(&Page) -> &'static str,
    spellings: &mut Vec<Spelling>,
) -> Terms {
    // For each slug, each spelling's count, in order of first use.
    let mut counts: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
    let mut sources: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    let per_page: Vec<Vec<(String, String)>> = pages.iter().map(&values).collect();
    for (page, values) in pages.iter().zip(&per_page) {
        for (name, slug) in values {
            let spelt = counts.entry(slug.clone()).or_default();
            match spelt.iter_mut().find(|(spelling, _)| spelling == name) {
                Some((_, count)) => *count += 1,
                None => spelt.push((name.clone(), 1)),
            }
            sources
                .entry(slug.clone())
                .or_default()
                .push(page.source.clone());
        }
    }
    let terms: Terms = counts
        .into_iter()
        .map(|(slug, spelt)| {
            // The most common spelling; the first used wins a tie.
            let mut best = &spelt[0];
            for candidate in &spelt[1..] {
                if candidate.1 > best.1 {
                    best = candidate;
                }
            }
            let pages = sources.remove(&slug).unwrap_or_default();
            let term = Term {
                name: best.0.clone(),
                pages,
            };
            (slug, term)
        })
        .collect();
    for (index, (page, values)) in pages.iter().zip(&per_page).enumerate() {
        for (name, slug) in values {
            let Some(term) = terms.get(slug) else {
                continue;
            };
            if *name != term.name {
                let diagnostic = Diagnostic::new(
                    Severity::Warning,
                    "taxonomy-spelling",
                    format!(
                        "the {kind} `{name}` is shown as `{}`, its most common spelling",
                        term.name
                    ),
                )
                .with_advice(format!(
                    "Spell a {kind} the same way on every Page. `{name}` and `{}` have the same slug, `{slug}`, so they're one {kind}.",
                    term.name
                ));
                spellings.push(Spelling {
                    page: index,
                    entry: entry(page),
                    diagnostic,
                });
            }
        }
    }
    terms
}

#[cfg(test)]
mod tests;
