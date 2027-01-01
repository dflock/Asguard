//! Issue #15: the build as a validator. Each check has a fixture that fails
//! it. Include checks are in `includes.rs` and `diagnostics.rs`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::{config, diagnostics::Severity};
use asguard_render::build::{Report, build, check};

fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("checks-{name}"));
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
    build(&config::load(site, &[]).unwrap(), site)
}

/// `code file:line: message` for each diagnostic, with the file relative to
/// the Content Folder, then `< file:line` for each include.
fn diagnostics(site: &Path, report: &Report) -> Vec<String> {
    let content = site.join("content");
    let show = |place: &asguard_core::diagnostics::Place| {
        format!(
            "{}:{}",
            place
                .file
                .strip_prefix(&content)
                .unwrap_or(&place.file)
                .display(),
            place.line.unwrap_or(0)
        )
    };
    report
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let mut line = format!("{} ", diagnostic.code);
            if let Some(place) = &diagnostic.place {
                line.push_str(&show(place));
            }
            for site in &diagnostic.included_from {
                line.push_str(" < ");
                line.push_str(&show(site));
            }
            format!("{line}: {}", diagnostic.message)
        })
        .collect()
}

#[test]
fn xrefs_must_name_a_page_and_an_id_it_defines() {
    let site = site(
        "xrefs",
        &[
            ("site.toml", "title = \"S\"\n"),
            (
                "content/posts/other.adoc",
                "= Other\n\n[[sec]]\n== Section\n",
            ),
            ("content/posts/_partial.adoc", "xref:nowhere.adoc[]\n"),
            (
                "content/posts/page.adoc",
                "= Page\n\n\
                 xref:other.adoc#sec[] xref:other.adoc#nope[]\n\n\
                 xref:missing.adoc[] xref:../../../outside.adoc[]\n\n\
                 <<no-such-id>> <<sec>>\n\n\
                 include::_partial.adoc[]\n",
            ),
        ],
    );
    let report = run(&site);
    assert_eq!(
        diagnostics(&site, &report),
        [
            "broken-anchor posts/page.adoc:3: `posts/other.adoc` has no ID `nope`",
            "broken-xref posts/page.adoc:5: `missing.adoc` names `posts/missing.adoc`, which isn't a Page",
            "broken-xref posts/page.adoc:5: `../../../outside.adoc` is outside the Content Folder",
            "broken-xref posts/page.adoc:7: no Page defines the ID `no-such-id`",
            "broken-xref posts/_partial.adoc:1 < posts/page.adoc:9: `nowhere.adoc` names `posts/nowhere.adoc`, which isn't a Page",
        ]
    );
}

#[test]
fn a_local_id_on_two_other_pages_is_ambiguous() {
    let site = site(
        "ambiguous",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("content/a.adoc", "= A\n\n[[dup]]\n== Dup\n"),
            ("content/b.adoc", "= B\n\n[[dup]]\n== Dup\n"),
            ("content/page.adoc", "= Page\n\nSee <<dup>>.\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(
        diagnostics(&site, &report),
        [
            "ambiguous-xref page.adoc:3: the ID `dup` is defined on more than one Page: `a.adoc`, `b.adoc`"
        ]
    );
    assert_eq!(
        report.diagnostics[0].advice.as_deref(),
        Some("name the Page, such as `xref:a.adoc#dup[]`")
    );
}

#[test]
fn acdcs_unresolved_reference_gives_way_to_another_page() {
    let site = site(
        "bibliography",
        &[
            ("site.toml", "title = \"S\"\n"),
            (
                "content/refs.adoc",
                "= Refs\n\n[bibliography]\n== References\n\n* [[[knuth84]]] Knuth.\n",
            ),
            ("content/page.adoc", "= Page\n\nSee <<knuth84>>.\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(diagnostics(&site, &report), Vec::<String>::new());
}

const DRAFT_SITE: &[(&str, &str)] = &[
    (
        "content/draft.adoc",
        "= Draft\n:page-draft:\n\n[[bit]]\nHi.\n",
    ),
    (
        "content/other-draft.adoc",
        "= Other\n:page-draft:\n\nxref:draft.adoc[]\n",
    ),
    (
        "content/page.adoc",
        "= Page\n\nxref:draft.adoc[] <<bit>> link:/draft/[the draft]\n",
    ),
];

#[test]
fn links_from_published_pages_to_unpublished_drafts_are_errors() {
    let mut files = vec![("site.toml", "title = \"S\"\n")];
    files.extend_from_slice(DRAFT_SITE);
    let site = site("drafts", &files);
    let report = run(&site);
    // A Draft's own links to Drafts aren't errors.
    assert_eq!(
        diagnostics(&site, &report),
        [
            "draft-link page.adoc:3: `draft.adoc` is the Draft `draft.adoc`, which isn't published",
            "draft-link page.adoc:3: `bit` is the Draft `draft.adoc`, which isn't published",
            "draft-link page.adoc:3: `/draft/` is the Draft `draft.adoc`, which isn't published",
        ]
    );

    let mut files = vec![("site.toml", "title = \"S\"\npublish_drafts = true\n")];
    files.extend_from_slice(DRAFT_SITE);
    let published = self::site("drafts-published", &files);
    assert_eq!(
        diagnostics(&published, &run(&published)),
        Vec::<String>::new()
    );
}

#[test]
fn images_are_checked_where_the_browser_fetches_them() {
    let site = site(
        "images",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("content/images/logo.png", "png"),
            ("content/posts/diagram.png", "png"),
            ("content/posts/here/diagram.png", "png"),
            ("content/posts/beside.png", "png"),
            (
                "content/posts/here.adoc",
                "= Here\n\n\
                 image::/images/logo.png[]\n\n\
                 image::diagram.png[]\n\n\
                 image::/images/missing.png[]\n\n\
                 image::../diagram.png[]\n\n\
                 image::https://example.com/x.png[]\n\n\
                 image::beside.png[]\n",
            ),
            (
                "content/posts/dir.adoc",
                "= Dir\n:imagesdir: /images\n\nimage::logo.png[]\n\nimage::nope.png[]\n",
            ),
        ],
    );
    let report = run(&site);
    // `/posts/here/` fetches relative images from `/posts/here/`, not from
    // the folder the source is in, so `beside.png` isn't found.
    assert_eq!(
        diagnostics(&site, &report),
        [
            "broken-image posts/dir.adoc:6: nothing is published at `/images/nope.png`, where `nope.png` points from this Page",
            "broken-image posts/here.adoc:7: nothing is published at `/images/missing.png`",
            "broken-image posts/here.adoc:13: nothing is published at `/posts/here/beside.png`, where `beside.png` points from this Page",
        ]
    );
}

#[test]
fn inline_svgs_are_read_from_the_pages_folder_inside_the_site() {
    let site = site(
        "inline",
        &[
            ("site.toml", "title = \"S\"\n"),
            (
                "content/posts/icon.svg",
                "<svg xmlns=\"http://www.w3.org/2000/svg\"><title>Icon</title></svg>",
            ),
            (
                "content/posts/page.adoc",
                "= Page\n\n\
                 image::icon.svg[opts=inline]\n\n\
                 image::/posts/icon.svg[opts=inline]\n\n\
                 image::../../../checks-inline-outside.svg[opts=inline]\n\n\
                 image::gone.svg[opts=inline]\n",
            ),
        ],
    );
    fs::write(site.with_file_name("checks-inline-outside.svg"), "<svg/>").unwrap();
    let report = run(&site);
    // acdc also warns when it can't embed one: those are converter warnings.
    let ours: Vec<String> = diagnostics(&site, &report)
        .into_iter()
        .filter(|line| !line.starts_with("converter-warning"))
        .collect();
    assert_eq!(
        ours,
        [
            "image-outside-site posts/page.adoc:5: `/posts/icon.svg` would be read from the filesystem's root, not the site, because `opts=inline` reads the file",
            "image-outside-site posts/page.adoc:7: `../../../checks-inline-outside.svg` is outside the Site Directory, so it isn't read",
            "broken-image posts/page.adoc:9: `gone.svg` doesn't exist: with `opts=inline` it's read from the Page's folder, `posts`",
        ]
    );
    // The relative one is embedded, read from the Page's folder.
    let html = fs::read_to_string(site.join("output/posts/page/index.html")).unwrap();
    assert!(html.contains("<title>Icon</title>"), "{html}");
}

#[test]
fn local_links_must_reach_something_published() {
    // acdc doesn't parse `link:/files/My%20CV.pdf[CV]` as a link: a `%` in a
    // `link:` target needs `++…++`.
    let site = site(
        "links",
        &[
            ("site.toml", "title = \"S\"\nurl_style = \"html\"\n"),
            ("content/files/My CV.pdf", "pdf"),
            ("content/images/a.png", "png"),
            ("content/blog/index.adoc", "= Blog\n\n[[top]]\n== Top\n"),
            (
                "content/page.adoc",
                "= Page\n\n\
                 link:++/files/My%20CV.pdf++[CV] link:/blog/[] link:/blog[] link:blog/index.html#top[]\n\n\
                 link:/files/gone.pdf[] link:/blog/#nope[] link:mailto:me@example.com[] <<#here>>\n\n\
                 image::/images/a.png[link=/files/gone.zip]\n\n\
                 [[here]]\nlink:++#here++[] link:++#missing++[]\n",
            ),
        ],
    );
    let report = run(&site);
    assert_eq!(
        diagnostics(&site, &report),
        [
            // Images, with their `link=` targets, come before links.
            "broken-link page.adoc:7: nothing is published at `/files/gone.zip`",
            "broken-link page.adoc:5: nothing is published at `/files/gone.pdf`",
            "broken-anchor page.adoc:5: `blog/index.adoc` has no ID `nope`",
            "broken-anchor page.adoc:10: `page.adoc` has no ID `missing`",
        ]
    );
}

#[test]
fn check_writes_nothing() {
    let site = site(
        "check",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("content/page.adoc", "= Page\n\nxref:missing.adoc[]\n"),
            ("content/images/a.png", "png"),
        ],
    );
    let report = check(&config::load(&site, &[]).unwrap(), &site);
    assert_eq!(report.pages, 1);
    assert_eq!(report.copied, 0);
    assert_eq!(
        diagnostics(&site, &report),
        ["broken-xref page.adoc:3: `missing.adoc` names `missing.adoc`, which isn't a Page"]
    );
    assert!(!site.join("output").exists());
}

#[test]
fn includes_that_are_missing_refused_or_too_large_are_errors() {
    let site = site(
        "includes",
        &[
            (
                "site.toml",
                "title = \"S\"\n\n[includes]\nmax_total_bytes = 30\n",
            ),
            (
                "content/_big.adoc",
                "This Partial is longer than the thirty-byte budget.\n",
            ),
            (
                "content/page.adoc",
                "= Page\n\n\
                 include::_gone.adoc[]\n\n\
                 include::_gone.adoc[opts=optional]\n\n\
                 include::../../../../etc/hostname[]\n",
            ),
            // Going over the budget stops the parse, so it's on its own Page.
            ("content/too-big.adoc", "= Big\n\ninclude::_big.adoc[]\n"),
        ],
    );
    let report = run(&site);
    let found: Vec<(&str, Severity)> = report
        .diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.severity))
        .collect();
    // An optional include that's missing isn't a problem.
    assert_eq!(
        found,
        [
            ("include-not-found", Severity::Error),
            ("include-refused", Severity::Error),
            ("include-too-large", Severity::Error),
        ]
    );
}
