//! `asguard build`: render every Page into its layout and copy the Static
//! Files (plan v5 §3 "Build pipeline", issue #9).
//!
//! Until URLs are computed (#13), each file keeps its Content Folder path in
//! the Output Folder, and a Page's `.adoc` or `.asciidoc` becomes `.html`.
//! Nothing in the Output Folder is deleted. Pages render in parallel; the
//! diagnostics come back in path order, whatever the thread timing.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use acdc_converters_core::document_attribute_text;
use asguard_core::{
    cascade::Cascade,
    config::SiteConfig,
    diagnostics::{self as found, Diagnostic, IncludeTree, Place, Severity},
    discovery::{self, Discovery, Kind, slash_path},
    docinfo::{Docinfo, docinfo},
    includes::SiteIncludes,
    meta::{PageMeta, locate_entry, page_meta},
    site::{Page, Parsed, SiteModel, StaticFile, index_page},
    urls::{self, PageUrlError, Url, UrlRules},
    validate::Validator,
    words::reading_minutes,
    xrefs::Links,
};
use minijinja::{Value, context, value::Serde};
use rayon::prelude::*;
use serde::Serialize;

use crate::{
    HIGHLIGHT_CSS, HighlightCss, Processor,
    layouts::{DEFAULT_LAYOUT, Layouts},
};

/// What a build did.
#[derive(Debug, Default)]
pub struct Report {
    /// Every problem, in a stable order: discovery, `_attributes.adoc`
    /// files, then each file in path order.
    pub diagnostics: Vec<Diagnostic>,
    /// Pages written, or for [`check`], Pages that would be.
    pub pages: usize,
    /// Drafts rendered but not written, because `publish_drafts` is off.
    pub drafts: usize,
    /// The Site Model: every Page that parsed, Drafts included, and the
    /// Static Files.
    pub site: SiteModel,
    /// How long each phase took.
    pub timings: Timings,
    /// Static Files and theme Assets copied.
    pub copied: usize,
    /// Static Files and theme Assets already up to date.
    pub unchanged: usize,
}

/// How long a build's phases took, for `asguard build --timings` and
/// `tools/perf`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Timings {
    /// The Site Model: discovery, parsing and Indexing.
    pub site_model: Duration,
    /// Checking xrefs, images and links against the Site Model.
    pub checks: Duration,
    /// Rendering the Pages into their layouts and writing them.
    pub render: Duration,
    /// Copying the Static Files and theme Assets.
    pub copy: Duration,
    /// The whole build, including dropping the parsed Documents.
    pub total: Duration,
}

/// What templates see as `site`.
#[derive(Serialize)]
struct SiteView<'a> {
    title: &'a str,
    url: Option<&'a str>,
    /// The site's `author`.
    author: Option<&'a str>,
    /// The highlight stylesheet's URL, when there is one.
    highlight_css: Option<String>,
    /// When the build started, in the site time zone, as RFC 3339 text.
    build_date: String,
    /// The `[extra]` table from `site.toml`.
    extra: &'a toml::Table,
}

/// What templates see as `page`: the header metadata and where the Page is.
#[derive(Serialize)]
struct PageView<'a> {
    #[serde(flatten)]
    meta: &'a PageMeta,
    /// The source path in the Content Folder, `/`-separated.
    source: String,
    /// The Page's URL, root-relative.
    url: String,
    /// The words a reader reads (#18).
    word_count: usize,
    /// Minutes to read it at `words_per_minute`, rounded up.
    reading_minutes: usize,
}

/// Everything a Page's render needs that's the same for every Page.
struct Shared<'a> {
    site: &'a SiteConfig,
    site_dir: &'a Path,
    content_dir: PathBuf,
    output_dir: PathBuf,
    cascade: Cascade,
    layouts: Layouts,
    site_view: Value,
    highlight: Option<HighlightCss>,
    rules: UrlRules,
    /// Whether to write output: off for [`check`].
    write: bool,
}

/// The folder in the Output Folder that a Theme's Assets are copied to, so
/// a theme links `/theme/css/main.css`, as in Pelican.
pub const THEME_OUTPUT_DIR: &str = "theme";

/// Build the site in `site_dir` into its Output Folder.
#[must_use]
pub fn build(site: &SiteConfig, site_dir: &Path) -> Report {
    run(site, site_dir, true)
}

/// Check the site in `site_dir`: everything [`build`] does, including
/// rendering into layouts, but nothing is written or copied. `Report::pages`
/// counts the Pages that would be written, and nothing is copied.
#[must_use]
pub fn check(site: &SiteConfig, site_dir: &Path) -> Report {
    run(site, site_dir, false)
}

/// Index the site in `site_dir` for `asguard index` (#17): discovery,
/// parsing and Indexing, with no checks or rendering, and nothing written.
/// `Report::pages` counts the Pages this build would publish and
/// `Report::drafts` the Drafts it wouldn't.
#[must_use]
pub fn index(site: &SiteConfig, site_dir: &Path) -> Report {
    let started = Instant::now();
    let mut report = Report::default();
    let Some(indexed) = index_site(site, site_dir, false, &mut report) else {
        return report;
    };
    report.timings.site_model = started.elapsed();
    let published = report.site.published(site.publish_drafts).count();
    report.pages = published;
    report.drafts = report.site.pages.len() - published;
    report
        .diagnostics
        .extend(indexed.shared.cascade.take_diagnostics());
    for (_, diagnostics) in indexed.per_page {
        report.diagnostics.extend(diagnostics);
    }
    finish(site, &mut report, started);
    report
}

/// What Indexing leaves for checking and rendering.
struct Indexing<'a> {
    shared: Shared<'a>,
    per_page: PerPage,
    kept: Vec<Kept>,
    statics: Vec<Copy>,
}

/// Discover, parse and index the site into `report.site`, and claim every
/// URL. `None` when the Content Folder can't be read.
fn index_site<'a>(
    site: &'a SiteConfig,
    site_dir: &'a Path,
    write: bool,
    report: &mut Report,
) -> Option<Indexing<'a>> {
    let (discovery, cascade, rules) = start(site, site_dir, report)?;
    let output_dir = site_dir.join(&site.output);
    let assets = theme_assets(site, site_dir, &mut report.diagnostics);
    let (pages, to_copy) = plan(
        &discovery,
        &rules,
        assets
            .as_ref()
            .map(|(dir, assets)| (dir.as_path(), assets.as_slice())),
        &mut report.diagnostics,
    );

    let highlight = highlight_css(site, &output_dir, write, &mut report.diagnostics);
    let site_view = site_view(site, highlight.as_ref());
    let layouts = Layouts::new(site, site_dir);
    report.diagnostics.extend(layouts.duplicates());
    let shared = Shared {
        site,
        site_dir,
        content_dir: site_dir.join(&site.content),
        output_dir,
        cascade,
        layouts,
        site_view,
        highlight,
        rules,
        write,
    };

    let (mut per_page, mut kept) = index_pages(&shared, &pages, &mut report.site);
    let statics = claim_urls(
        &shared,
        &mut report.site,
        &mut per_page,
        &mut kept,
        to_copy,
        &mut report.diagnostics,
    );
    report.site.sort_collections(&site.collections);
    add_spellings(&shared, &mut report.site, &mut per_page, &kept);
    report.site.static_files = statics
        .iter()
        .map(|copy| StaticFile {
            source: copy.source.clone(),
            url: copy.url.href.clone(),
            output: copy.url.output.clone(),
        })
        .collect();
    Some(Indexing {
        shared,
        per_page,
        kept,
        statics,
    })
}

/// Sort out the diagnostics and stop the clock.
fn finish(site: &SiteConfig, report: &mut Report, started: Instant) {
    dedupe(&mut report.diagnostics);
    if site.strict {
        found::make_strict(&mut report.diagnostics);
    }
    report.timings.total = started.elapsed();
}

fn run(site: &SiteConfig, site_dir: &Path, write: bool) -> Report {
    let started = Instant::now();
    let mut report = Report::default();
    let Some(Indexing {
        shared,
        mut per_page,
        kept,
        statics,
    }) = index_site(site, site_dir, write, &mut report)
    else {
        return report;
    };
    report.timings.site_model = started.elapsed();

    // Checks and rendering resolve xrefs against the whole Site Model (#14),
    // so it's shared with every thread's converter, then taken back.
    let checks_started = Instant::now();
    let links = Arc::new(Links::new(
        Arc::new(std::mem::take(&mut report.site)),
        &shared.content_dir,
        site.publish_drafts,
    ));
    add_checks(&links, site_dir, &mut per_page);
    report.timings.checks = checks_started.elapsed();

    let render_started = Instant::now();
    let rendered: Vec<(Rendered, Vec<Diagnostic>)> = links
        .model()
        .pages
        .par_iter()
        .zip(kept.par_iter())
        .map_init(
            || Processor::with_links(site, Arc::clone(&links)).map_err(|err| err.to_string()),
            |processor, (page, document)| match processor {
                Ok(processor) => render_page(&shared, processor, page, document),
                Err(err) => (Rendered::Failed, vec![processor_error(err)]),
            },
        )
        .collect();
    let model = Arc::clone(links.model());
    drop(links);
    report.site = Arc::try_unwrap(model).unwrap_or_else(|model| (*model).clone());
    report.timings.render = render_started.elapsed();
    let copy_started = Instant::now();
    let copied: Vec<(Copied, Option<Diagnostic>)> = if write {
        statics
            .par_iter()
            .map(|copy| copy_static(&shared, &copy.source, &copy.url.output))
            .collect()
    } else {
        Vec::new()
    };
    report.timings.copy = copy_started.elapsed();
    drop(kept);

    report.diagnostics.extend(shared.cascade.take_diagnostics());
    add_rendered(&mut report, per_page, rendered);
    add_copied(&mut report, copied);
    finish(site, &mut report, started);
    report
}

/// The Theme's Assets folder and the Assets in it, when the site has a
/// Theme.
fn theme_assets(
    site: &SiteConfig,
    site_dir: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<(PathBuf, Vec<PathBuf>)> {
    let dir = site_dir
        .join(site.theme.as_ref()?)
        .join(discovery::THEME_ASSETS_DIR);
    match discovery::theme_assets(site, site_dir) {
        Ok((assets, found)) => {
            diagnostics.extend(found);
            Some((dir, assets))
        }
        Err(err) => {
            diagnostics.push(Diagnostic::new(
                Severity::Error,
                "theme-unreadable",
                format!("can't read the Theme's Assets: {err}"),
            ));
            None
        }
    }
}

/// What layouts see as `site`.
fn site_view(site: &SiteConfig, highlight: Option<&HighlightCss>) -> Value {
    Value::from(Serde(SiteView {
        title: &site.title,
        url: site.url.as_ref().map(AsRef::as_ref),
        author: site.author.as_deref(),
        highlight_css: highlight.map(|_| format!("/{HIGHLIGHT_CSS}")),
        build_date: jiff::Timestamp::now()
            .to_zoned_datetime(site.time_zone())
            .strftime("%Y-%m-%dT%H:%M:%S%:z")
            .to_string(),
        extra: &site.extra,
    }))
}

/// Discovery, the attribute cascade and the URL rules: what a build needs
/// before it can plan. `None` when one fails, which is in `report`.
fn start(
    site: &SiteConfig,
    site_dir: &Path,
    report: &mut Report,
) -> Option<(Discovery, Cascade, UrlRules)> {
    let discovery = match discovery::discover(site, site_dir) {
        Ok(discovery) => discovery,
        Err(err) => {
            report.diagnostics.push(Diagnostic::new(
                Severity::Error,
                "content-unreadable",
                format!("can't read the Content Folder: {err}"),
            ));
            return None;
        }
    };
    report
        .diagnostics
        .extend(discovery.diagnostics.iter().cloned());
    let cascade = match Cascade::new(site, site_dir) {
        Ok(cascade) => cascade,
        Err(err) => {
            report.diagnostics.push(Diagnostic::new(
                Severity::Error,
                "parser-options",
                format!("can't configure the parser: {err}"),
            ));
            return None;
        }
    };
    let rules = match UrlRules::new(
        site.url_style,
        &site.page_url,
        &site.static_urls,
        &site.collections,
    ) {
        Ok(rules) => rules,
        Err(err) => {
            report
                .diagnostics
                .push(Diagnostic::new(Severity::Error, "invalid-config", err));
            return None;
        }
    };
    Some((discovery, cascade, rules))
}

/// Pages, by their source paths in the Content Folder, and the files to
/// copy: Static Files with their URLs from `rules`, then theme Assets in
/// `theme/`. A `[static_urls]` entry that matches no Static File is
/// reported. Output collisions are found later, by [`claim_urls`], once
/// Pages have URLs.
fn plan(
    discovery: &Discovery,
    rules: &UrlRules,
    assets: Option<(&Path, &[PathBuf])>,
    diagnostics: &mut Vec<Diagnostic>,
) -> (Vec<PathBuf>, Vec<Copy>) {
    let pages = discovery
        .of_kind(Kind::Page)
        .map(|file| file.path.clone())
        .collect();
    let mut used = BTreeSet::new();
    let mut copies: Vec<Copy> = discovery
        .of_kind(Kind::StaticFile)
        .map(|file| {
            let (url, key) = rules.static_file(&file.path);
            used.extend(key.map(str::to_owned));
            Copy {
                source: discovery.content_dir.join(&file.path),
                from_content: Some(file.path.clone()),
                url,
            }
        })
        .collect();
    for key in rules.static_url_keys().filter(|key| !used.contains(*key)) {
        diagnostics.push(Diagnostic::new(
            Severity::Warning,
            "unused-pattern",
            format!("`static_urls` entry `{key}` matches no Static File"),
        ));
    }
    if let Some((dir, assets)) = assets {
        copies.extend(assets.iter().map(|asset| Copy {
            source: dir.join(asset),
            from_content: None,
            url: urls::file_url(&format!("/{THEME_OUTPUT_DIR}/{}", slash_path(asset))),
        }));
    }
    (pages, copies)
}

/// A Static File or theme Asset to copy.
struct Copy {
    /// Its full path.
    source: PathBuf,
    /// Its path in the Content Folder; none for a theme Asset.
    from_content: Option<PathBuf>,
    url: Url,
}

/// Give each output path to one source: published Pages in path order,
/// then Static Files, then theme Assets. Two Pages, or a Page and a Static
/// File, with one output path is an error naming both, and only the first
/// is written. A theme Asset gives way without one: the site wins over its
/// Theme. Pages that lose are taken out of the Site Model and not rendered.
fn claim_urls(
    shared: &Shared<'_>,
    model: &mut SiteModel,
    per_page: &mut PerPage,
    kept: &mut Vec<Kept>,
    copies: Vec<Copy>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Copy> {
    let mut claimed: BTreeMap<PathBuf, String> = BTreeMap::new();
    claimed.insert(
        PathBuf::from(HIGHLIGHT_CSS),
        "the highlight stylesheet".to_owned(),
    );
    let collision = |output: &Path, first: &str| {
        Diagnostic::new(
            Severity::Error,
            "output-collision",
            format!(
                "this would be written to `{}`, like `{first}`, so it isn't written",
                slash_path(output)
            ),
        )
    };
    // Each model Page's entry in `per_page`.
    let slots: Vec<usize> = per_page
        .iter()
        .enumerate()
        .filter_map(|(slot, (parsed, _))| parsed.then_some(slot))
        .collect();
    let mut lost = Vec::new();
    for (index, page) in model.pages.iter().enumerate() {
        if page.meta.draft && !shared.site.publish_drafts {
            continue;
        }
        if let Some(first) = claimed.get(&page.output) {
            let diagnostic = collision(&page.output, first);
            lost.push((
                index,
                at_file(diagnostic, &shared.content_dir.join(&page.source)),
            ));
        } else {
            claimed.insert(page.output.clone(), slash_path(&page.source));
        }
    }
    for (index, diagnostic) in lost.into_iter().rev() {
        model.pages.remove(index);
        kept.remove(index);
        let slot = &mut per_page[slots[index]];
        slot.0 = false;
        slot.1.push(diagnostic);
    }
    copies
        .into_iter()
        .filter(
            |copy| match (claimed.get(&copy.url.output), &copy.from_content) {
                (None, source) => {
                    let name = source.as_deref().map_or_else(
                        || format!("the theme's `{}`", slash_path(&copy.url.output)),
                        slash_path,
                    );
                    claimed.insert(copy.url.output.clone(), name);
                    true
                }
                (Some(first), Some(_)) => {
                    diagnostics.push(at_file(collision(&copy.url.output, first), &copy.source));
                    false
                }
                (Some(_), None) => false,
            },
        )
        .collect()
}

/// Gather the Tags and Categories, and add each spelling warning to its
/// Page's diagnostics, at the entry when the Page's own text has it.
fn add_spellings(
    shared: &Shared<'_>,
    model: &mut SiteModel,
    per_page: &mut PerPage,
    kept: &[Kept],
) {
    let spellings = model.index_taxonomies();
    if spellings.is_empty() {
        return;
    }
    // Each model Page's entry in `per_page`.
    let slots: Vec<usize> = per_page
        .iter()
        .enumerate()
        .filter_map(|(slot, (parsed, _))| parsed.then_some(slot))
        .collect();
    for spelling in spellings {
        let page = &model.pages[spelling.page];
        let path = shared.content_dir.join(&page.source);
        let diagnostic = locate_entry(
            spelling.diagnostic,
            &path,
            &kept[spelling.page].text,
            spelling.entry,
        );
        per_page[slots[spelling.page]].1.push(diagnostic);
    }
}

/// Count the copies and add their diagnostics to `report`.
fn add_copied(report: &mut Report, copied: Vec<(Copied, Option<Diagnostic>)>) {
    for (copy, diagnostic) in copied {
        match copy {
            Copied::Yes => report.copied += 1,
            Copied::Unchanged => report.unchanged += 1,
            Copied::Failed => {}
        }
        report.diagnostics.extend(diagnostic);
    }
}

/// Check every Page's xrefs, images and links (#15), and add the
/// diagnostics to each Page's, after its Indexing ones.
fn add_checks(links: &Links, site_dir: &Path, per_page: &mut PerPage) {
    let checked = Validator::new(links, site_dir).check_all();
    let slots = per_page.iter_mut().filter(|(parsed, _)| *parsed);
    for ((_, diagnostics), found) in slots.zip(checked) {
        diagnostics.extend(found);
    }
}

/// Make the highlight stylesheet, when the site has one, and write it
/// unless `write` is off.
fn highlight_css(
    site: &SiteConfig,
    output_dir: &Path,
    write_it: bool,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<HighlightCss> {
    let highlight = Processor::new(site)
        .and_then(|processor| processor.highlight_css())
        .map_err(|err| {
            diagnostics.push(Diagnostic::new(
                Severity::Error,
                "highlight-css",
                format!("can't make the highlight stylesheet: {err}"),
            ));
        })
        .ok()??;
    let path = output_dir.join(HIGHLIGHT_CSS);
    if !write_it {
        return Some(highlight);
    }
    if let Err(err) = write(&path, highlight.css.as_bytes()) {
        diagnostics.push(unwritable(&path, &err));
        return None;
    }
    Some(highlight)
}

/// Parse, render and write one Page. Returns whether it was written.
/// What happened to one Page.
enum Rendered {
    Written,
    /// A Draft, rendered for its diagnostics but not written.
    Draft,
    Failed,
}

/// One Page's Site Model entry and kept Document, if it parsed, and its
/// diagnostics.
type Indexed = (Option<(Page, Kept)>, Vec<Diagnostic>);

/// What Indexing found for each planned Page: whether it parsed, and its
/// diagnostics so far.
type PerPage = Vec<(bool, Vec<Diagnostic>)>;

/// Indexing: parse every Page in parallel and add what the Site Model needs
/// to `model`. Each Document is kept, in the same order, for rendering.
fn index_pages(
    shared: &Shared<'_>,
    pages: &[PathBuf],
    model: &mut SiteModel,
) -> (PerPage, Vec<Kept>) {
    let indexed: Vec<Indexed> = pages
        .par_iter()
        .map_init(
            || Processor::new(shared.site).map_err(|err| err.to_string()),
            |processor, source| match processor {
                Ok(processor) => index_one(shared, processor, source),
                Err(err) => (None, vec![processor_error(err)]),
            },
        )
        .collect();
    let mut per_page = Vec::with_capacity(indexed.len());
    let mut kept = Vec::with_capacity(indexed.len());
    for (found, diagnostics) in indexed {
        per_page.push((found.is_some(), diagnostics));
        if let Some((page, document)) = found {
            model.pages.push(page);
            kept.push(document);
        }
    }
    (per_page, kept)
}

/// Count the renders and add each Page's diagnostics to `report`. Each
/// Page's render diagnostics follow its Indexing ones, so they stay in path
/// order. A Page that didn't parse has no render.
fn add_rendered(
    report: &mut Report,
    per_page: PerPage,
    rendered: Vec<(Rendered, Vec<Diagnostic>)>,
) {
    let mut rendered = rendered.into_iter();
    for (parsed, mut diagnostics) in per_page {
        if parsed && let Some((outcome, more)) = rendered.next() {
            match outcome {
                Rendered::Written => report.pages += 1,
                Rendered::Draft => report.drafts += 1,
                Rendered::Failed => {}
            }
            diagnostics.extend(more);
        }
        report.diagnostics.extend(diagnostics);
    }
}

/// A parsed Page, kept from Indexing for rendering.
struct Kept {
    text: String,
    parsed: acdc_parser::ParseResult,
    tree: IncludeTree,
    docinfo: Docinfo,
}

/// The diagnostic when a thread can't set up its parser and converter.
fn processor_error(err: &str) -> Diagnostic {
    Diagnostic::new(
        Severity::Error,
        "parser-options",
        format!("can't configure the converter: {err}"),
    )
}

/// Parse one Page and index it: its Site Model entry, and the Document and
/// docinfo rendering needs. `None` when it can't be parsed.
fn index_one(shared: &Shared<'_>, processor: &Processor, source: &Path) -> Indexed {
    let path = shared.content_dir.join(source);
    let mut diagnostics = Vec::new();
    let Some((text, parsed, tree)) = parse_page(shared, processor, &path, &mut diagnostics) else {
        return (None, diagnostics);
    };
    // acdc warns about a local ID the Page doesn't define, but another Page
    // may define it (#14). The checks report the ones that don't resolve.
    diagnostics.extend(
        found::diagnostics(&parsed, &tree)
            .into_iter()
            .filter(|diagnostic| diagnostic.code != "unresolved-reference"),
    );
    let doc = parsed.document();
    let collection = shared.site.membership(source);
    let (meta, problems) = page_meta(doc, &path, &text, shared.site, collection.as_ref());
    diagnostics.extend(problems);
    let (docinfo, problems) = docinfo(doc, &path, &text, shared.site_dir);
    diagnostics.extend(problems);
    if let Some(diagnostic) = style_mismatch(shared.highlight.as_ref(), &parsed, &path, &text) {
        diagnostics.push(diagnostic);
    }
    let url = match shared.rules.page(source, &meta) {
        Ok(url) => url,
        Err(err) => {
            diagnostics.push(at_file(no_url(&err), &path));
            return (None, diagnostics);
        }
    };
    let page = index_page(Parsed {
        source,
        url,
        parsed: &parsed,
        tree: &tree,
        meta,
    });
    let kept = Kept {
        text,
        parsed,
        tree,
        docinfo,
    };
    (Some((page, kept)), diagnostics)
}

/// The diagnostic for a Page with no URL.
fn no_url(err: &PageUrlError) -> Diagnostic {
    match err {
        PageUrlError::Undated { .. } => Diagnostic::new(
            Severity::Error,
            "undated-page",
            format!("this Page has no URL: {err}"),
        )
        .with_advice(
            "Set `:page-pubdate:`, or `:page-draftdate:` on a Draft, or start the file name with the date, as in `2024-05-08-my-post.adoc`.",
        ),
        PageUrlError::Invalid(_) => Diagnostic::new(
            Severity::Error,
            "no-url",
            format!("this Page has no URL: {err}"),
        ),
    }
}

/// Render one Page into its layout and write it. A Draft goes through every
/// step, so its problems are reported, but it's written only when
/// `publish_drafts` is on (the `draft` Profile).
fn render_page(
    shared: &Shared<'_>,
    processor: &Processor,
    page: &Page,
    kept: &Kept,
) -> (Rendered, Vec<Diagnostic>) {
    let path = shared.content_dir.join(&page.source);
    let mut diagnostics = Vec::new();
    let folder = path.parent().unwrap_or(shared.content_dir.as_path());
    let html = match processor.render_page(&kept.parsed, &page.source, folder) {
        Ok(rendered) => {
            diagnostics.extend(
                rendered
                    .warnings
                    .iter()
                    .map(|warning| Diagnostic::from_converter_warning(warning, &kept.tree)),
            );
            rendered.html
        }
        Err(err) => {
            diagnostics.push(at_file(
                Diagnostic::new(
                    Severity::Error,
                    "render-error",
                    format!("can't convert this Page to HTML: {err}"),
                ),
                &path,
            ));
            return (Rendered::Failed, diagnostics);
        }
    };

    let (layout, template) = layout(shared, &page.meta, &path, &kept.text, &mut diagnostics);
    let view = PageView {
        meta: &page.meta,
        source: slash_path(&page.source),
        url: page.url.clone(),
        word_count: page.word_count,
        reading_minutes: reading_minutes(page.word_count, shared.site.words_per_minute),
    };
    let html = match template {
        Some(template) => {
            match shared.layouts.render(
                &template,
                page_context(shared, &view, html, &kept.docinfo, &layout),
            ) {
                Ok(html) => html,
                Err(err) => {
                    diagnostics.push(layout_error(&shared.layouts, &template, &err));
                    return (Rendered::Failed, diagnostics);
                }
            }
        }
        None => return (Rendered::Failed, diagnostics),
    };
    if page.meta.draft && !shared.site.publish_drafts {
        return (Rendered::Draft, diagnostics);
    }
    if !shared.write {
        return (Rendered::Written, diagnostics);
    }
    let path = shared.output_dir.join(&page.output);
    match write(&path, html.as_bytes()) {
        Ok(()) => (Rendered::Written, diagnostics),
        Err(err) => {
            diagnostics.push(unwritable(&path, &err));
            (Rendered::Failed, diagnostics)
        }
    }
}

/// Read and parse a Page, with its include tree for locating problems.
fn parse_page(
    shared: &Shared<'_>,
    processor: &Processor,
    page: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<(String, acdc_parser::ParseResult, IncludeTree)> {
    let text = match fs::read_to_string(page) {
        Ok(text) => text,
        Err(err) => {
            diagnostics.push(at_file(
                Diagnostic::new(
                    Severity::Error,
                    "page-unreadable",
                    format!("can't read this Page: {err}"),
                ),
                page,
            ));
            return None;
        }
    };
    let includes = match SiteIncludes::new(shared.site_dir) {
        Ok(includes) => includes,
        Err(err) => {
            diagnostics.push(Diagnostic::new(
                Severity::Error,
                "site-unreadable",
                format!("can't resolve the site directory: {err}"),
            ));
            return None;
        }
    };
    let attributes = shared.cascade.page(page);
    let options = match processor.page_options(&attributes, includes.loader()) {
        Ok(options) => options,
        Err(err) => {
            diagnostics.push(at_file(
                Diagnostic::new(
                    Severity::Error,
                    "parser-options",
                    format!("can't configure the parser for this Page: {err}"),
                ),
                page,
            ));
            return None;
        }
    };
    let parsed = acdc_parser::parse_file(page, &options);
    let tree = IncludeTree::new(page, &includes);
    match parsed {
        Ok(parsed) => Some((text, parsed, tree)),
        Err(err) => {
            diagnostics.push(Diagnostic::from_parse_error(&err, &tree));
            None
        }
    }
}

/// The layout name and template for a Page. A `:page-layout:` that names no
/// template is an error, and the Page gets the default layout.
fn layout(
    shared: &Shared<'_>,
    meta: &PageMeta,
    page: &Path,
    text: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> (String, Option<String>) {
    let find = |name: &str, diagnostics: &mut Vec<Diagnostic>| match shared.layouts.find(name) {
        Ok(found) => found,
        Err(err) => {
            diagnostics.push(Diagnostic::new(
                Severity::Error,
                "layout-unreadable",
                format!("can't look for layout `{name}`: {err}"),
            ));
            None
        }
    };
    let requested = meta
        .attributes
        .get("layout")
        .map(|name| name.trim())
        .filter(|name| !name.is_empty() && *name != DEFAULT_LAYOUT);
    if let Some(name) = requested {
        if let Some(template) = find(name, diagnostics) {
            return (name.to_owned(), Some(template));
        }
        diagnostics.push(locate_entry(
            Diagnostic::new(
                Severity::Error,
                "unknown-layout",
                format!("there's no layout `{name}`, so the Page gets `{DEFAULT_LAYOUT}`"),
            )
            .with_advice(format!(
                "Add `{name}.html.jinja` to the site's `templates/` folder or the theme's."
            )),
            page,
            text,
            "page-layout",
        ));
    }
    (DEFAULT_LAYOUT.to_owned(), find(DEFAULT_LAYOUT, diagnostics))
}

fn page_context(
    shared: &Shared<'_>,
    page: &PageView<'_>,
    html: String,
    docinfo: &Docinfo,
    layout: &str,
) -> Value {
    context! {
        site => shared.site_view.clone(),
        page => Value::from(Serde(page)),
        content => Value::from_safe_string(html),
        docinfo => context! {
            head => Value::from_safe_string(docinfo.head.clone()),
            header => Value::from_safe_string(docinfo.header.clone()),
            footer => Value::from_safe_string(docinfo.footer.clone()),
        },
        layout => layout,
    }
}

/// A template error, at the template's file and line when MiniJinja knows
/// them.
fn layout_error(layouts: &Layouts, template: &str, err: &minijinja::Error) -> Diagnostic {
    let name = err.name().unwrap_or(template);
    let mut message = format!("layout template `{name}`: {}", err.kind());
    if let Some(detail) = err.detail() {
        message.push_str(": ");
        message.push_str(detail);
    }
    let mut diagnostic = Diagnostic::new(Severity::Error, "layout-error", message);
    if let Some(path) = layouts.path(name) {
        diagnostic.place = Some(Place {
            file: path,
            line: err.line().and_then(|line| u32::try_from(line).ok()),
            column: None,
        });
    }
    diagnostic
}

/// A warning when a Page's `highlight-style` isn't the one the site's
/// stylesheet was made for: class names differ between styles.
fn style_mismatch(
    highlight: Option<&HighlightCss>,
    parsed: &acdc_parser::ParseResult,
    page: &Path,
    text: &str,
) -> Option<Diagnostic> {
    let highlight = highlight?;
    let attributes = parsed.document().attributes();
    let value = |name| document_attribute_text(attributes.get(name)).map(str::trim);
    if value("highlight-css") != Some("class") {
        return None;
    }
    let style = value("highlight-style").filter(|style| !style.is_empty());
    if style == highlight.style.as_deref() {
        return None;
    }
    Some(locate_entry(
        Diagnostic::new(
            Severity::Warning,
            "highlight-style-mismatch",
            format!(
                "this Page's `highlight-style` is `{}`, but the site's highlight stylesheet is for `{}`, so its source blocks get the wrong colours",
                style.unwrap_or("(the default)"),
                highlight.style.as_deref().unwrap_or("(the default)")
            ),
        )
        .with_advice(
            "Set `highlight-style` in `site.toml`'s `[attributes]`, or set `:highlight-css: inline` on this Page.",
        ),
        page,
        text,
        "highlight-style",
    ))
}

enum Copied {
    Yes,
    Unchanged,
    Failed,
}

/// Copy a Static File, unless the copy has the same size and modification
/// time. The copy gets the source's modification time.
/// Copy a Static File or theme Asset, `from` its full path, unless the copy
/// is up to date.
fn copy_static(shared: &Shared<'_>, from: &Path, output: &Path) -> (Copied, Option<Diagnostic>) {
    let to = shared.output_dir.join(output);
    let result = (|| -> io::Result<Copied> {
        let metadata = fs::metadata(from)?;
        let modified = metadata.modified()?;
        if let Ok(existing) = fs::metadata(&to)
            && existing.is_file()
            && existing.len() == metadata.len()
            && existing.modified().is_ok_and(|time| time == modified)
        {
            return Ok(Copied::Unchanged);
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(from, &to)?;
        fs::File::options()
            .write(true)
            .open(&to)?
            .set_modified(modified)?;
        Ok(Copied::Yes)
    })();
    match result {
        Ok(copy) => (copy, None),
        Err(err) => (
            Copied::Failed,
            Some(at_file(
                Diagnostic::new(
                    Severity::Error,
                    "static-copy",
                    format!("can't copy this file to `{}`: {err}", to.display()),
                ),
                from,
            )),
        ),
    }
}

/// Write `contents` to `path`, unless it already holds exactly that.
/// Comparing is cheaper than rewriting: on btrfs, closing a file that was
/// truncated starts its writeback, so rebuilding the 17,100-Page corpus onto
/// a spinning disk took 60 s with every Page rewritten and 4.6 s without
/// (`tools/perf`). Unchanged Pages also keep their mtimes, for deploys.
fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    if fs::metadata(path).is_ok_and(|existing| existing.len() == contents.len() as u64)
        && fs::read(path).is_ok_and(|existing| existing == contents)
    {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, contents)
}

fn unwritable(path: &Path, err: &io::Error) -> Diagnostic {
    at_file(
        Diagnostic::new(
            Severity::Error,
            "output-unwritable",
            format!("can't write this file: {err}"),
        ),
        path,
    )
}

fn at_file(mut diagnostic: Diagnostic, file: &Path) -> Diagnostic {
    diagnostic.place = Some(Place {
        file: file.to_owned(),
        line: None,
        column: None,
    });
    diagnostic
}

/// Drop repeats, such as one broken template reported by every Page that
/// uses it. The first of each stays where it was.
fn dedupe(diagnostics: &mut Vec<Diagnostic>) {
    let mut seen = BTreeSet::new();
    diagnostics.retain(|diagnostic| seen.insert(format!("{diagnostic:?}")));
}
