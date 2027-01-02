//! `asguard index --json` (#17): the Site Model as JSON for external
//! scripts, such as the site's stats plots.
//!
//! This is a documented, versioned view, not the internal Site Model, so
//! Indexing can change without breaking scripts. `docs/index-json.md` is
//! the schema. Adding a field keeps [`SCHEMA`]; removing or renaming one, or
//! changing its type or meaning, bumps it.

use std::collections::BTreeMap;

use jiff::ZonedDateTime;
use serde::Serialize;

use crate::{
    config::SiteConfig,
    discovery::slash_path,
    meta::rfc3339,
    site::{Page, SiteModel},
    words::reading_minutes,
};

/// The schema version.
pub const SCHEMA: u32 = 1;

/// The whole file.
#[derive(Debug, Serialize)]
pub struct Index<'a> {
    /// [`SCHEMA`].
    pub schema: u32,
    /// `asguard` and its version.
    pub generator: String,
    /// The site's settings that scripts need.
    pub site: IndexSite<'a>,
    /// Every Page, Drafts included, in Content Folder path order.
    pub pages: Vec<IndexPage<'a>>,
}

/// The site.
#[derive(Debug, Serialize)]
pub struct IndexSite<'a> {
    /// The absolute site URL, ending in `/`, or `null`.
    pub url: Option<&'a str>,
    /// The site title.
    pub title: &'a str,
}

/// One Page.
#[derive(Debug, Serialize)]
pub struct IndexPage<'a> {
    /// Its path in the Content Folder, with `/` separators.
    pub source: String,
    /// Its root-relative, percent-encoded URL.
    pub url: &'a str,
    /// The plain-text title, or `null`.
    pub title: Option<&'a str>,
    /// `:page-slug:`, or the file name without its extension.
    pub slug: &'a str,
    /// `:description:`, or `null`.
    pub description: Option<&'a str>,
    /// The authors' names. Email addresses are left out.
    pub authors: Vec<&'a str>,
    /// `:page-pubdate:` as RFC 3339, or `null`.
    #[serde(serialize_with = "rfc3339")]
    pub pubdate: Option<ZonedDateTime>,
    /// `:page-draftdate:` as RFC 3339, or `null`.
    #[serde(serialize_with = "rfc3339")]
    pub draftdate: Option<ZonedDateTime>,
    /// `revdate` as RFC 3339, or `null`.
    #[serde(serialize_with = "rfc3339")]
    pub revdate: Option<ZonedDateTime>,
    /// `:page-draft:` is set.
    pub draft: bool,
    /// `:page-unlisted:` is set.
    pub unlisted: bool,
    /// Whether this build, with its Profiles, publishes the Page.
    pub published: bool,
    /// The Tags as written.
    pub tags: &'a [String],
    /// The slug of each of `tags`, in the same order.
    pub tag_slugs: &'a [String],
    /// The Category's display name, if the Page has one.
    pub category: Option<&'a str>,
    /// The Category's slug.
    pub category_slug: Option<&'a str>,
    /// `:keywords:`, split at commas.
    pub keywords: &'a [String],
    /// Every `page-*` attribute, without the prefix.
    pub attributes: &'a BTreeMap<String, String>,
    /// The Collection it's in, if any.
    pub collection: Option<&'a str>,
    /// The words a reader reads.
    pub word_count: usize,
    /// Minutes to read it at `words_per_minute`, rounded up.
    pub reading_minutes: usize,
}

impl<'a> Index<'a> {
    /// The index of `model`, as `site` builds it.
    #[must_use]
    pub fn new(site: &'a SiteConfig, model: &'a SiteModel) -> Self {
        Self {
            schema: SCHEMA,
            generator: format!("asguard {}", env!("CARGO_PKG_VERSION")),
            site: IndexSite {
                url: site.url.as_ref().map(url::Url::as_str),
                title: &site.title,
            },
            pages: model
                .pages
                .iter()
                .map(|page| IndexPage::new(page, site))
                .collect(),
        }
    }
}

impl<'a> IndexPage<'a> {
    fn new(page: &'a Page, site: &SiteConfig) -> Self {
        let meta = &page.meta;
        Self {
            source: slash_path(&page.source),
            url: &page.url,
            title: meta.title.as_deref(),
            slug: &meta.slug,
            description: meta.description.as_deref(),
            authors: meta
                .authors
                .iter()
                .map(|author| author.name.as_str())
                .collect(),
            pubdate: meta.pubdate.clone(),
            draftdate: meta.draftdate.clone(),
            revdate: meta.revdate.clone(),
            draft: meta.draft,
            unlisted: meta.unlisted,
            published: site.publish_drafts || !meta.draft,
            tags: &meta.written_tags,
            tag_slugs: &meta.tag_slugs,
            category: meta.category.as_deref(),
            category_slug: meta.category_slug.as_deref(),
            keywords: &meta.keywords,
            attributes: &meta.attributes,
            collection: meta.collection.as_deref(),
            word_count: page.word_count,
            reading_minutes: reading_minutes(page.word_count, site.words_per_minute),
        }
    }
}
