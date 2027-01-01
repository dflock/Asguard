//! Issue #12: the Site Model that Indexing builds, before rendering.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::{
    config,
    site::{AnchorKind, Location, Page, SiteModel, SummarySource},
};
use asguard_render::build::{Report, build};

fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("site-model-{name}"));
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(site.join("content")).unwrap();
    for (path, text) in files {
        let path = site.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    site
}

fn run(site: &Path) -> Report {
    let config = config::load(site, &[]).unwrap();
    build(&config, site)
}

fn page<'a>(model: &'a SiteModel, source: &str) -> &'a Page {
    model
        .page(Path::new(source))
        .unwrap_or_else(|| panic!("no Page {source}"))
}

/// `file:line`, relative to the site, then where it was included from.
fn at(site: &Path, location: &Location) -> String {
    let show = |place: &asguard_core::diagnostics::Place| {
        format!(
            "{}:{}",
            place.file.strip_prefix(site).unwrap().display(),
            place.line.unwrap()
        )
    };
    std::iter::once(show(&location.place))
        .chain(location.included_from.iter().map(show))
        .collect::<Vec<_>>()
        .join(" < ")
}

const GUIDE: &str = "\
[#guide]
= Guide: The Long Way
:sectnums:

Intro with a link:/files/a.pdf[PDF], https://example.com[a site] and \
image:icons/i.svg[icon]. See *<<_details,the details>>*.footnote:[Or xref:other.adoc#intro[].]

[discrete]
== Not In The TOC

[[fig]]
.A figure
image::/images/a.png[A]

== Details

Some [[here]]text.

include::../partials/more.adoc[]

=== Deeper

Text.
";

const MORE: &str = "\
[[included]]
An included paragraph with <<fig>> and https://example.org.
";

/// The guide site, built under `name`: its folder and Site Model. The
/// Documents are dropped by the time this returns, so everything the tests
/// see is owned by the model.
fn guide_site(name: &str) -> (PathBuf, SiteModel) {
    let site = site(
        name,
        &[
            ("site.toml", "title = \"S\"\n"),
            ("content/guide.adoc", GUIDE),
            ("partials/more.adoc", MORE),
            (
                "content/other.adoc",
                "= Other\n:page-draft:\n\n[[intro]]\nHi.\n",
            ),
            ("content/images/a.png", "png"),
        ],
    );
    let report = run(&site);
    // The guide's PDF, its icon and its xref to a Draft don't resolve.
    let codes: Vec<&str> = report
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    assert_eq!(codes, ["draft-link", "broken-image", "broken-link"]);
    (site, report.site)
}

#[test]
fn indexing_finds_every_page_and_static_file() {
    let (site, model) = guide_site("pages");
    assert_eq!(
        model
            .pages
            .iter()
            .map(|page| page.source.display().to_string())
            .collect::<Vec<_>>(),
        ["guide.adoc", "other.adoc"]
    );
    assert_eq!(
        model
            .static_files
            .iter()
            .map(|file| file.output.display().to_string())
            .collect::<Vec<_>>(),
        ["images/a.png"]
    );
    // Drafts are indexed and marked.
    let other = page(&model, "other.adoc");
    assert!(other.meta.draft);
    assert_eq!(model.published(false).count(), 1);
    assert_eq!(model.published(true).count(), 2);

    let guide = page(&model, "guide.adoc");
    assert_eq!(guide.meta.title.as_deref(), Some("Guide: The Long Way"));
    assert_eq!(guide.url, "/guide/");
    assert_eq!(guide.output, Path::new("guide/index.html"));
    assert_eq!(guide.includes, [site.join("partials/more.adoc")]);
    // Whole top-level blocks within the budget: the paragraph, the discrete
    // heading and the figure.
    assert_eq!(
        guide.summary.source,
        SummarySource::Preamble {
            blocks: vec![0, 1, 2]
        }
    );
    assert!(
        guide
            .summary
            .text
            .starts_with("Intro with a PDF, a site and"),
        "{}",
        guide.summary.text
    );
}

#[test]
fn anchors_and_toc_entries_are_indexed() {
    let (site, model) = guide_site("anchors");
    let guide = page(&model, "guide.adoc");
    let anchors: Vec<(String, AnchorKind, Option<String>, String)> = guide
        .anchors
        .iter()
        .map(|anchor| {
            (
                anchor.id.clone(),
                anchor.kind,
                anchor.title.clone(),
                at(&site, &anchor.location),
            )
        })
        .collect();
    assert_eq!(
        anchors,
        [
            (
                "_deeper".into(),
                AnchorKind::Section { level: 2 },
                Some("Deeper".into()),
                "content/guide.adoc:20".into()
            ),
            (
                "_details".into(),
                AnchorKind::Section { level: 1 },
                Some("Details".into()),
                "content/guide.adoc:14".into()
            ),
            (
                "_not_in_the_toc".into(),
                AnchorKind::DiscreteHeading,
                Some("Not In The TOC".into()),
                "content/guide.adoc:7".into()
            ),
            (
                "fig".into(),
                AnchorKind::Other,
                Some("A figure".into()),
                "content/guide.adoc:10".into()
            ),
            (
                "guide".into(),
                AnchorKind::Document,
                Some("Guide: The Long Way".into()),
                "content/guide.adoc:1".into()
            ),
            (
                "here".into(),
                AnchorKind::Other,
                None,
                "content/guide.adoc:16".into()
            ),
            (
                "included".into(),
                AnchorKind::Other,
                None,
                "partials/more.adoc:1 < content/guide.adoc:18".into()
            ),
        ]
    );
    assert!(guide.anchor("fig").is_some());
    assert!(guide.anchor("missing").is_none());

    let toc: Vec<(&str, u8, &str, Option<&str>)> = guide
        .toc
        .iter()
        .map(|entry| {
            (
                entry.id.as_str(),
                entry.level,
                entry.title.as_str(),
                entry.number.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        toc,
        [
            ("_details", 1, "Details", Some("1")),
            ("_deeper", 2, "Deeper", Some("1.1"))
        ]
    );
}

#[test]
fn xrefs_links_and_images_are_indexed_where_they_are_written() {
    let (site, model) = guide_site("references");
    let guide = page(&model, "guide.adoc");
    let xrefs: Vec<(&str, bool, Option<&str>, String)> = guide
        .xrefs
        .iter()
        .map(|xref| {
            (
                xref.target.as_str(),
                xref.local,
                xref.text.as_deref(),
                at(&site, &xref.location),
            )
        })
        .collect();
    assert_eq!(
        xrefs,
        [
            (
                "_details",
                true,
                Some("the details"),
                "content/guide.adoc:5".into()
            ),
            (
                "fig",
                true,
                None,
                "partials/more.adoc:2 < content/guide.adoc:18".into()
            ),
            (
                "other.adoc#intro",
                false,
                None,
                "content/guide.adoc:5".into()
            ),
        ]
    );

    let links: Vec<(&str, String)> = guide
        .links
        .iter()
        .map(|link| (link.target.as_str(), at(&site, &link.location)))
        .collect();
    assert_eq!(
        links,
        [
            ("/files/a.pdf", "content/guide.adoc:5".into()),
            ("https://example.com", "content/guide.adoc:5".into()),
            (
                "https://example.org",
                "partials/more.adoc:2 < content/guide.adoc:18".into()
            ),
        ]
    );

    let images: Vec<(&str, bool, String)> = guide
        .images
        .iter()
        .map(|image| {
            (
                image.target.as_str(),
                image.inline,
                at(&site, &image.location),
            )
        })
        .collect();
    assert_eq!(
        images,
        [
            ("icons/i.svg", true, "content/guide.adoc:5".into()),
            ("/images/a.png", false, "content/guide.adoc:10".into()),
        ]
    );
}

#[test]
fn summaries_follow_the_plan_rule() {
    let long = "word ".repeat(150);
    let site = site(
        "summaries",
        &[
            ("site.toml", "title = \"S\"\n"),
            (
                "content/described.adoc",
                "= D\n:description: Said so.\n\n[abstract]\nAn abstract.\n",
            ),
            (
                "content/abstract.adoc",
                "= A\n\nFirst.\n\n[abstract]\nThe abstract.\n",
            ),
            // Blocks fit in the budget, but a figure alone isn't enough: the
            // first paragraph always comes along.
            (
                "content/figure.adoc",
                &format!("= F\n\n.Cap\nimage::a.png[]\n\n{long}\n\nAfter.\n\n== S\n\nText.\n"),
            ),
            (
                "content/budget.adoc",
                "= B\n:summary-words: 3\n\nOne two.\n\n// a comment\n\nThree.\n\nFour five.\n",
            ),
            (
                "content/no-preamble.adoc",
                "= N\n\n== First\n\nIn the section.\n\n=== Nested\n\nNot this.\n",
            ),
            ("content/empty.adoc", "= E\n"),
            ("content/figure/a.png", "png"),
        ],
    );
    let report = run(&site);
    assert_eq!(report.diagnostics, []);
    let summary = |source: &str| {
        let page = page(&report.site, source);
        (page.summary.source.clone(), page.summary.text.clone())
    };
    assert_eq!(
        summary("described.adoc"),
        (SummarySource::Description, "Said so.".into())
    );
    assert_eq!(
        summary("abstract.adoc"),
        (SummarySource::Abstract { block: 1 }, "The abstract.".into())
    );
    assert_eq!(
        summary("figure.adoc").0,
        SummarySource::Preamble { blocks: vec![0, 1] }
    );
    assert_eq!(
        summary("budget.adoc"),
        (
            SummarySource::Preamble { blocks: vec![0, 2] },
            "One two. Three.".into()
        )
    );
    assert_eq!(
        summary("no-preamble.adoc"),
        (
            SummarySource::FirstSection {
                section: 0,
                blocks: vec![0]
            },
            "In the section.".into()
        )
    );
    assert_eq!(summary("empty.adoc"), (SummarySource::None, String::new()));
}

#[test]
fn the_site_model_is_owned() {
    fn owned<T: Send + Sync + 'static>() {}
    owned::<SiteModel>();
}
