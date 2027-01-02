//! The Site Model: what Indexing copies out of each parsed Page, so the rest
//! of the build can see every Page at once (plan v5 §3 "Build pipeline",
//! issue #12).
//!
//! Everything here is owned (ADR 0001). A Page's parsed Document can be
//! dropped after Indexing, and Listings, validation and templates still have
//! what they need. Rendering still needs the Document, so the build keeps it
//! separately.
//!
//! Indexing copies:
//!
//! - the header metadata ([`PageMeta`], issue #7);
//! - the anchors any xref can target: the document, sections, discrete
//!   headings, blocks and inline anchors, with their titles and reftext;
//! - the TOC entries;
//! - every xref, link and image target, at its file and line, even inside an
//!   include;
//! - the files the Page included;
//! - the summary: which blocks it is, and its plain text.

use std::{
    cmp::Reverse,
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use acdc_converters_core::{InlineTextTransform, visitor::is_non_content_block};
use acdc_parser::{
    FormatKind, ParseResult,
    ast::{
        AttributesRef, BlockKind, BlockRef, ContentRef, DocumentRef, InlineKind, LocationRef,
        StructuralRef,
    },
};
use serde::Serialize;

use crate::{
    collections::{Collection, SortKey},
    diagnostics::{IncludeTree, Place},
    meta::PageMeta,
    taxonomy::{self, Spelling, Terms},
    urls::Url,
    words,
};

/// The default `summary-words`: how many words of the preamble a summary
/// takes, as Pelican's `SUMMARY_MAX_LENGTH`.
pub const SUMMARY_WORDS: usize = 140;

/// Every Page and Static File in the site, in path order.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SiteModel {
    /// The Pages, Drafts included, in Content Folder path order.
    pub pages: Vec<Page>,
    /// The Static Files and the Theme's Assets.
    pub static_files: Vec<StaticFile>,
    /// Each Collection's Pages by source, Drafts included, in its `sort`
    /// order: newest first, then Pages without that date, each in path
    /// order. Set by [`SiteModel::sort_collections`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub collections: BTreeMap<String, Vec<PathBuf>>,
    /// The Tags, by slug. Set by [`SiteModel::index_taxonomies`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub tags: Terms,
    /// The Categories, by slug.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub categories: Terms,
}

impl SiteModel {
    /// The Page whose source is `source`, a path in the Content Folder.
    #[must_use]
    pub fn page(&self, source: &Path) -> Option<&Page> {
        self.pages
            .binary_search_by(|page| page.source.as_path().cmp(source))
            .ok()
            .and_then(|index| self.pages.get(index))
    }

    /// Put each Collection's Pages in its `sort` order. Call it once the
    /// Site Model has all its Pages.
    pub fn sort_collections(&mut self, collections: &BTreeMap<String, Collection>) {
        self.collections = collections
            .iter()
            .map(|(name, collection)| {
                let mut pages: Vec<&Page> = self
                    .pages
                    .iter()
                    .filter(|page| page.meta.collection.as_deref() == Some(name.as_str()))
                    .collect();
                // Newest first; `None` sorts after every date. Ties stay in
                // path order, since the sort is stable.
                pages.sort_by_key(|page| {
                    let meta = &page.meta;
                    let date = match collection.sort {
                        SortKey::Pubdate => meta.pubdate.as_ref(),
                        SortKey::Draftdate => meta.draftdate.as_ref(),
                        SortKey::Revdate => meta.revdate.as_ref(),
                    };
                    Reverse(date.map(jiff::ZonedDateTime::timestamp))
                });
                let sources = pages.iter().map(|page| page.source.clone()).collect();
                (name.clone(), sources)
            })
            .collect();
    }

    /// Gather the Tags and Categories, and give each Page the display
    /// names of its own (see [`crate::taxonomy`]). Call it once the Site
    /// Model has all its Pages. Returns the spelling warnings.
    pub fn index_taxonomies(&mut self) -> Vec<Spelling> {
        let (tags, categories, spellings) = taxonomy::index(&mut self.pages);
        self.tags = tags;
        self.categories = categories;
        spellings
    }

    /// The Pages of the Collection `name`, in its `sort` order, Drafts
    /// included.
    pub fn collection(&self, name: &str) -> impl Iterator<Item = &Page> {
        self.collections
            .get(name)
            .into_iter()
            .flatten()
            .filter_map(|source| self.page(source))
    }

    /// The Pages that will be published: Drafts only when `publish_drafts`
    /// is on.
    pub fn published(&self, publish_drafts: bool) -> impl Iterator<Item = &Page> {
        self.pages
            .iter()
            .filter(move |page| publish_drafts || !page.meta.draft)
    }
}

/// A file published as it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StaticFile {
    /// Where it comes from: the Content Folder or the Theme's Assets.
    pub source: PathBuf,
    /// Its URL: root-relative and percent-encoded.
    pub url: String,
    /// Its path in the Output Folder.
    pub output: PathBuf,
}

/// One Page, as Indexing found it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Page {
    /// Its path in the Content Folder, such as `posts/tech/foo.adoc`.
    pub source: PathBuf,
    /// Its URL: root-relative and percent-encoded (#13).
    pub url: String,
    /// Its path in the Output Folder.
    pub output: PathBuf,
    /// The header metadata.
    pub meta: PageMeta,
    /// The files it included, in the order they were first read.
    pub includes: Vec<PathBuf>,
    /// Every ID an xref can point at.
    pub anchors: Vec<Anchor>,
    /// The TOC entries, in document order.
    pub toc: Vec<TocEntry>,
    /// Every xref, in document order.
    pub xrefs: Vec<Xref>,
    /// Every link, in document order.
    pub links: Vec<Link>,
    /// Every image, block or inline, in document order.
    pub images: Vec<Image>,
    /// Text that looks like an inline macro, which acdc left as text because
    /// it doesn't know the name (#16).
    pub unknown_macros: Vec<UnknownMacro>,
    /// The summary for Listings, Feeds and search.
    pub summary: Summary,
    /// The words a reader reads (#18, [`crate::words`]).
    pub word_count: usize,
}

impl Page {
    /// The anchor with `id`.
    #[must_use]
    pub fn anchor(&self, id: &str) -> Option<&Anchor> {
        self.anchors
            .binary_search_by(|anchor| anchor.id.as_str().cmp(id))
            .ok()
            .and_then(|index| self.anchors.get(index))
    }
}

/// Where something is written: a file, line and column, and where that file
/// was included from, innermost first. Empty for the Page itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Location {
    pub place: Place,
    pub included_from: Vec<Place>,
}

/// What kind of thing an anchor names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum AnchorKind {
    /// The document itself, by its header ID.
    Document,
    /// A section, at its level: 1 for `==`.
    Section { level: u8 },
    /// A discrete heading: a link target, but not in the TOC.
    DiscreteHeading,
    /// A block, an inline anchor or a bibliography entry.
    Other,
}

/// An ID an xref can point at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Anchor {
    pub id: String,
    #[serde(flatten)]
    pub kind: AnchorKind,
    /// The title as plain text, for empty xref text.
    pub title: Option<String>,
    /// Its reftext, which wins over the title in xref text.
    pub reftext: Option<String>,
    pub location: Location,
}

/// A TOC entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TocEntry {
    pub id: String,
    /// 1 for `==`.
    pub level: u8,
    /// The title as plain text.
    pub title: String,
    /// The section number, with `:sectnums:`.
    pub number: Option<String>,
}

/// A cross reference: `xref:` or `<<…>>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Xref {
    /// The target as written, such as `other.adoc#intro` or `intro`.
    pub target: String,
    /// Whether the target is in the same Page.
    pub local: bool,
    /// The author's link text as plain text; none when it's empty.
    pub text: Option<String>,
    pub location: Location,
}

/// A link: a `link:` macro, a URL macro or a bare URL.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Link {
    pub target: String,
    pub location: Location,
}

/// An image.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Image {
    /// The target as written.
    pub target: String,
    /// What acdc writes as `src`: the target after the Page's `imagesdir`,
    /// as a URL the browser resolves against the Page's URL.
    pub src: String,
    /// `image:` rather than `image::`.
    pub inline: bool,
    /// An SVG with `opts=inline`: acdc reads the file and puts it in the
    /// Page, from the Page's folder.
    pub embedded: bool,
    /// Its `link=` target, unless that's `self` or `none`.
    pub link: Option<String>,
    pub location: Location,
}

/// Text like `name:target[`, left as text because acdc doesn't know the
/// macro `name`. Monospace spans aren't searched, since they're where
/// people write about syntax.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnknownMacro {
    /// The macro name, such as `pagelist`.
    pub name: String,
    /// The text up to and including `[`, such as `pagelist:blog[`.
    pub text: String,
    pub location: Location,
}

/// A Page's summary: where it comes from (plan v5 §4 "Page summaries"), and
/// its plain text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub source: SummarySource,
    /// The summary as plain text, for `<meta name="description">` and search.
    pub text: String,
}

/// Where a summary comes from, in order of preference. Blocks are named by
/// their index among the document's top-level blocks, or a section's, so
/// they can be found again in the same Document when it's rendered (#22).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum SummarySource {
    /// `:description:`.
    Description,
    /// The first `[abstract]` block among the top-level blocks.
    Abstract { block: usize },
    /// Top-level blocks before the first section.
    Preamble { blocks: Vec<usize> },
    /// With no preamble, blocks of the first section, which is top-level
    /// block `section`.
    FirstSection { section: usize, blocks: Vec<usize> },
    /// Nothing to summarise.
    #[default]
    None,
}

/// What Indexing needs to know about one parsed Page.
pub struct Parsed<'a> {
    /// Its path in the Content Folder.
    pub source: &'a Path,
    /// Its URL, from [`crate::urls::UrlRules::page`].
    pub url: Url,
    pub parsed: &'a ParseResult,
    /// For locating nodes inside includes.
    pub tree: &'a IncludeTree,
    /// Its header metadata, already read with [`crate::meta::page_meta`].
    pub meta: PageMeta,
}

/// Copy what the Site Model needs out of one parsed Page.
#[must_use]
pub fn index_page(page: Parsed<'_>) -> Page {
    let doc = page.parsed.document();
    let locate = |location: LocationRef<'_>| {
        let (place, included_from) = page.tree.place(location);
        Location {
            place,
            included_from,
        }
    };
    let mut walk = Walk::new(doc, &locate);
    walk.document();
    let toc: Vec<TocEntry> = doc
        .toc_entries()
        .map(|entry| TocEntry {
            id: entry.id().to_owned(),
            level: entry.level(),
            title: entry.title().map_or_else(String::new, plain),
            number: doc
                .references()
                .get(entry.id())
                .and_then(acdc_parser::ast::ReferenceTargetRef::section_number)
                .map(str::to_owned),
        })
        .collect();
    let mut anchors: Vec<Anchor> = doc
        .references()
        .iter()
        .map(|(id, target)| {
            let location = locate(target.location());
            let kind = if target.is_document() {
                AnchorKind::Document
            } else if let Some(entry) = toc.iter().find(|entry| entry.id == id) {
                AnchorKind::Section { level: entry.level }
            } else if walk.discrete.contains(&location.place) {
                AnchorKind::DiscreteHeading
            } else {
                AnchorKind::Other
            };
            Anchor {
                id: id.to_owned(),
                kind,
                title: target.title().map(plain).filter(|title| !title.is_empty()),
                reftext: target.xreflabel().map(plain),
                location,
            }
        })
        .collect();
    anchors.sort_by(|a, b| a.id.cmp(&b.id));
    let summary = summary(doc, &page.meta);
    Page {
        source: page.source.to_owned(),
        url: page.url.href,
        output: page.url.output,
        includes: page.tree.includes().map(Path::to_owned).collect(),
        anchors,
        toc,
        xrefs: walk.xrefs,
        links: walk.links,
        images: walk.images,
        unknown_macros: walk.unknown_macros,
        summary,
        word_count: words::word_count(doc),
        meta: page.meta,
    }
}

/// Each `name:target[` or `name::target[` in `text`: its byte offset, the
/// name and the text up to `[`. A name starts with a letter after a space or
/// punctuation, not after a word character, `\`, `/`, `.` or `:`.
fn macro_like(text: &str) -> Vec<(usize, &str, &str)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut start = 0;
    while start < bytes.len() {
        let preceded = start
            .checked_sub(1)
            .and_then(|before| bytes.get(before))
            .is_some_and(|before| {
                before.is_ascii_alphanumeric()
                    || matches!(before, b'_' | b'-' | b'\\' | b'/' | b'.' | b':')
            });
        if !bytes[start].is_ascii_alphabetic() || preceded {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < bytes.len()
            && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'_' | b'-'))
        {
            end += 1;
        }
        let name = &text[start..end];
        let mut at = end;
        if bytes.get(at) == Some(&b':') {
            at += 1;
            if bytes.get(at) == Some(&b':') {
                at += 1;
            }
            while at < bytes.len()
                && !bytes[at].is_ascii_whitespace()
                && !matches!(bytes[at], b'[' | b']')
            {
                at += 1;
            }
            if bytes.get(at) == Some(&b'[') {
                found.push((start, name, &text[start..=at]));
                start = at + 1;
                continue;
            }
        }
        start = end.max(start + 1);
    }
    found
}

/// Move `place` past `before`, the text between it and a match.
fn shift(place: &mut Place, before: &str) {
    let newlines = before.matches('\n').count();
    let tail = before.rsplit('\n').next().unwrap_or(before);
    let width = u32::try_from(tail.chars().count()).unwrap_or(u32::MAX);
    if newlines == 0 {
        place.column = place.column.map(|column| column.saturating_add(width));
    } else {
        place.line = place
            .line
            .map(|line| line.saturating_add(u32::try_from(newlines).unwrap_or(u32::MAX)));
        place.column = Some(width.saturating_add(1));
    }
}

/// Whether `target` starts with a URL scheme, such as `https:` or `data:`.
#[must_use]
pub fn has_scheme(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// Content as plain text, as a Page's title is (#7, S2).
fn plain(content: ContentRef<'_>) -> String {
    InlineTextTransform::default()
        .rendered()
        .decode_char_refs(true)
        .line_break(" ")
        .content_to_string(content)
        .trim()
        .to_owned()
}

/// A walk over every inline in a Document, collecting xrefs, links and
/// images. Footnotes are walked once, from the document's list, not where
/// they're referenced.
struct Walk<'doc, 'l> {
    doc: DocumentRef<'doc>,
    locate: &'l dyn Fn(LocationRef<'_>) -> Location,
    xrefs: Vec<Xref>,
    links: Vec<Link>,
    images: Vec<Image>,
    unknown_macros: Vec<UnknownMacro>,
    /// How many monospace spans the walk is inside.
    monospace: usize,
    /// Where each discrete heading starts, to tell its anchor apart.
    discrete: Vec<Place>,
}

impl<'doc, 'l> Walk<'doc, 'l> {
    fn new(doc: DocumentRef<'doc>, locate: &'l dyn Fn(LocationRef<'_>) -> Location) -> Self {
        Self {
            doc,
            locate,
            xrefs: Vec::new(),
            links: Vec::new(),
            images: Vec::new(),
            unknown_macros: Vec::new(),
            monospace: 0,
            discrete: Vec::new(),
        }
    }

    fn document(&mut self) {
        if let Some(header) = self.doc.header() {
            self.content(header.title());
            self.content(header.subtitle());
        }
        for node in self.doc.descendants() {
            self.node(node);
        }
        for footnote in self.doc.footnotes() {
            self.content(Some(footnote.content()));
        }
    }

    /// The inline content of one structural node; its children come later in
    /// the walk.
    fn node(&mut self, node: StructuralRef<'doc>) {
        match node {
            StructuralRef::Block(block) => self.block(block),
            StructuralRef::ListItem(item) => self.content(Some(item.principal())),
            StructuralRef::DescriptionListTerm(term) => self.content(Some(term.content())),
            StructuralRef::DescriptionListDefinition(definition) => {
                self.content(definition.principal());
            }
            StructuralRef::TableCell(cell) => {
                for footnote in cell.footnotes() {
                    self.content(Some(footnote.content()));
                }
            }
            _ => {}
        }
    }

    fn block(&mut self, block: BlockRef<'doc>) {
        match block.kind() {
            BlockKind::Section(section) => self.content(section.title()),
            BlockKind::DiscreteHeading(heading) => {
                self.discrete.push((self.locate)(block.location()).place);
                self.content(heading.title());
            }
            _ => self.content(block.metadata().title()),
        }
        match block.kind() {
            BlockKind::Paragraph(paragraph) => self.content(Some(paragraph.content())),
            BlockKind::DelimitedVerse(verse) => {
                self.content(Some(verse.content()));
                self.content(verse.attribution());
                self.content(verse.citetitle());
            }
            BlockKind::DelimitedQuote(quote) => {
                self.content(quote.attribution());
                self.content(quote.citetitle());
            }
            BlockKind::Image(image) => {
                let metadata = block.metadata();
                self.image(
                    image.source().to_string(),
                    false,
                    metadata.attributes(),
                    metadata.options().contains("inline"),
                    block.location(),
                );
            }
            _ => {}
        }
    }

    fn content(&mut self, content: Option<ContentRef<'_>>) {
        let Some(content) = content else { return };
        for node in content.inlines() {
            match node.kind() {
                InlineKind::CrossReference(xref) => {
                    let text = plain(xref.text());
                    self.xrefs.push(Xref {
                        target: xref.target().to_owned(),
                        local: xref.target_is_local(),
                        text: (!text.is_empty()).then_some(text),
                        location: (self.locate)(node.location()),
                    });
                    self.content(Some(xref.text()));
                }
                InlineKind::Link(link) => {
                    self.link(link.target().to_string(), node.location());
                    self.content(Some(link.text()));
                }
                InlineKind::UrlMacro(url) => {
                    self.link(url.target().to_string(), node.location());
                    self.content(Some(url.text()));
                }
                InlineKind::Autolink(url) => self.link(url.target().to_string(), node.location()),
                InlineKind::Image(image) => self.image(
                    image.source().to_string(),
                    true,
                    image.attributes(),
                    image.options().contains("inline"),
                    node.location(),
                ),
                InlineKind::Formatted(span) => {
                    let monospace = span.kind() == FormatKind::Monospace;
                    self.monospace += usize::from(monospace);
                    self.content(Some(span.content()));
                    self.monospace -= usize::from(monospace);
                }
                InlineKind::Plain(text) if self.monospace == 0 && !text.is_escaped() => {
                    // A missing include leaves its directive as text, and is
                    // reported as `include-not-found` already.
                    let found = macro_like(text.text())
                        .into_iter()
                        .filter(|(_, name, _)| *name != "include");
                    for (offset, name, found) in found {
                        let mut location = (self.locate)(node.location());
                        shift(&mut location.place, &text.text()[..offset]);
                        self.unknown_macros.push(UnknownMacro {
                            name: name.to_owned(),
                            text: found.to_owned(),
                            location,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    fn image(
        &mut self,
        target: String,
        inline: bool,
        attributes: AttributesRef<'_>,
        opts_inline: bool,
        location: LocationRef<'_>,
    ) {
        let text = |name: &str| {
            attributes
                .get(name)
                .and_then(acdc_parser::ast::AttributeValueRef::as_str)
                .map(str::to_owned)
        };
        let svg = text("format").as_deref() == Some("svg") || target.contains(".svg");
        let imagesdir = self
            .doc
            .attributes()
            .get("imagesdir")
            .and_then(|value| value.as_str())
            .filter(|dir| !dir.is_empty());
        let src = match imagesdir {
            Some(dir) if !target.starts_with('/') && !has_scheme(&target) => {
                format!("{}/{target}", dir.trim_end_matches('/'))
            }
            _ => target.clone(),
        };
        self.images.push(Image {
            src,
            target,
            inline,
            embedded: svg && opts_inline,
            link: text("link").filter(|link| link != "self" && link != "none"),
            location: (self.locate)(location),
        });
    }

    fn link(&mut self, target: String, location: LocationRef<'_>) {
        self.links.push(Link {
            target,
            location: (self.locate)(location),
        });
    }
}

/// The summary, by the rule in plan v5 §4 "Page summaries": `:description:`,
/// then an `[abstract]` block, then the preamble's top-level blocks within
/// the `summary-words` budget, always up to and including the first
/// paragraph. With no preamble, the first section's blocks, the same way.
fn summary(doc: DocumentRef<'_>, meta: &PageMeta) -> Summary {
    if let Some(description) = &meta.description {
        return Summary {
            source: SummarySource::Description,
            text: description.clone(),
        };
    }
    let blocks: Vec<BlockRef<'_>> = doc.blocks().collect();
    if let Some(block) = blocks
        .iter()
        .position(|block| block.metadata().style() == Some("abstract"))
    {
        return Summary {
            source: SummarySource::Abstract { block },
            text: text_of(&blocks[block..=block]),
        };
    }
    let budget = doc
        .attributes()
        .get("summary-words")
        .and_then(|value| value.as_str())
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(SUMMARY_WORDS);
    let first_section = blocks
        .iter()
        .position(|block| matches!(block.kind(), BlockKind::Section(_)));
    let preamble = &blocks[..first_section.unwrap_or(blocks.len())];
    let chosen = choose(preamble, budget);
    if !chosen.is_empty() {
        let text = text_of(&chosen.iter().map(|&i| preamble[i]).collect::<Vec<_>>());
        return Summary {
            source: SummarySource::Preamble { blocks: chosen },
            text,
        };
    }
    if let Some(section) = first_section
        && let BlockKind::Section(first) = blocks[section].kind()
    {
        let inner: Vec<BlockRef<'_>> = first.blocks().collect();
        let chosen = choose(&inner, budget);
        if !chosen.is_empty() {
            let text = text_of(&chosen.iter().map(|&i| inner[i]).collect::<Vec<_>>());
            return Summary {
                source: SummarySource::FirstSection {
                    section,
                    blocks: chosen,
                },
                text,
            };
        }
    }
    Summary {
        source: SummarySource::None,
        text: String::new(),
    }
}

/// Which of `blocks` a summary takes: whole blocks while the words fit in
/// `budget`, but always up to and including the first paragraph. Comments
/// and attribute entries are skipped, and a nested section ends it.
fn choose(blocks: &[BlockRef<'_>], budget: usize) -> Vec<usize> {
    let mut chosen = Vec::new();
    let mut words = 0;
    let mut paragraph = false;
    for (index, block) in blocks.iter().enumerate() {
        if is_non_content_block(*block) {
            continue;
        }
        if matches!(block.kind(), BlockKind::Section(_)) {
            break;
        }
        let count = word_count(&text_of(std::slice::from_ref(block)));
        if paragraph && words + count > budget {
            break;
        }
        words += count;
        chosen.push(index);
        paragraph |= matches!(block.kind(), BlockKind::Paragraph(_));
    }
    chosen
}

/// The plain text of `blocks` and everything inside them, paragraph by
/// paragraph.
fn text_of(blocks: &[BlockRef<'_>]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut add = |content: Option<ContentRef<'_>>| {
        if let Some(content) = content {
            let text = plain(content);
            if !text.is_empty() {
                parts.push(text);
            }
        }
    };
    for block in blocks {
        for node in std::iter::once(StructuralRef::Block(*block)).chain(block.descendants()) {
            match node {
                StructuralRef::Block(block) => match block.kind() {
                    BlockKind::Paragraph(paragraph) => add(Some(paragraph.content())),
                    BlockKind::DelimitedVerse(verse) => add(Some(verse.content())),
                    _ => {}
                },
                StructuralRef::ListItem(item) => add(Some(item.principal())),
                StructuralRef::DescriptionListTerm(term) => add(Some(term.content())),
                StructuralRef::DescriptionListDefinition(definition) => {
                    add(definition.principal());
                }
                _ => {}
            }
        }
    }
    parts.join(" ")
}

/// Words, as Word Count counts them (S4): whitespace-separated tokens with a
/// letter or digit.
fn word_count(text: &str) -> usize {
    text.split_whitespace()
        .filter(|token| token.chars().any(char::is_alphanumeric))
        .count()
}

#[cfg(test)]
mod tests;
