//! Issue #14: xrefs link to their target's URL, from the file they're
//! written in.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::config;
use asguard_render::build::{Report, build};

fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("xrefs-{name}"));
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

/// Every `<a href="…">text</a>` in a written file, as `href text`.
fn links(site: &Path, output: &str) -> Vec<String> {
    let html = fs::read_to_string(site.join("output").join(output)).unwrap();
    html.split("<a href=\"")
        .skip(1)
        .map(|rest| {
            let (href, rest) = rest.split_once('"').unwrap();
            let text = rest.split_once('>').unwrap().1;
            let text = text.split_once("</a>").unwrap().0;
            format!("{href} {text}")
        })
        .collect()
}

#[test]
fn an_xref_in_a_partial_resolves_from_the_partial() {
    let site = site(
        "partial",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("content/blog/tech/foo.adoc", "= Foo\n"),
            (
                "content/partials/notes/shared.adoc",
                "See xref:../../blog/tech/foo.adoc[text].\n",
            ),
            (
                "content/pages/a.adoc",
                "= A\n\ninclude::../partials/notes/shared.adoc[]\n",
            ),
            (
                "content/guide/deep/b.adoc",
                "= B\n\ninclude::../../partials/notes/shared.adoc[]\n",
            ),
        ],
    );
    let report = run(&site);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert_eq!(links(&site, "pages/a/index.html"), ["/blog/tech/foo/ text"]);
    assert_eq!(
        links(&site, "guide/deep/b/index.html"),
        ["/blog/tech/foo/ text"]
    );
}

#[test]
fn every_form_of_target_and_its_link_text() {
    let site = site(
        "forms",
        &[
            ("site.toml", "title = \"S\"\nurl_style = \"html\"\n"),
            (
                "content/posts/other.adoc",
                "= Other Page\n\n[[sec]]\n== A Section\n\n[[ref,Its Reftext]]\n== Labelled\n",
            ),
            (
                "content/posts/labelled.adoc",
                "[[top,Labelled Page]]\n= Labelled\n",
            ),
            ("content/posts/draft.adoc", "= Draft\n:page-draft:\n"),
            (
                "content/posts/index.adoc",
                "= Posts\n\n\
                 xref:other.adoc[] \
                 xref:other.adoc#sec[] \
                 xref:other#sec[] \
                 xref:other#[] \
                 <<other.adoc>> \
                 xref:other.adoc#ref[] \
                 xref:other.adoc#sec[Mine] \
                 xref:other.adoc#nowhere[] \
                 xref:labelled.adoc[] \
                 xref:../index.adoc[] \
                 xref:missing.adoc[Missing] \
                 xref:draft.adoc[Draft]\n",
            ),
            ("content/index.adoc", "= Home\n"),
        ],
    );
    run(&site);
    assert_eq!(
        links(&site, "posts/index.html"),
        [
            "/posts/other.html Other Page",
            "/posts/other.html#sec A Section",
            "/posts/other.html#sec A Section",
            "/posts/other.html Other Page",
            "/posts/other.html Other Page",
            "/posts/other.html#ref Its Reftext",
            "/posts/other.html#sec Mine",
            "/posts/other.html#nowhere other.html",
            "/posts/labelled.html Labelled Page",
            "/ Home",
            "missing.html Missing",
            "draft.html Draft",
        ]
    );
}

#[test]
fn a_local_id_defined_on_one_other_page_links_there() {
    let site = site(
        "local",
        &[
            ("site.toml", "title = \"S\"\nurl_style = \"html\"\n"),
            (
                "content/refs.adoc",
                "= Refs\n\n[bibliography]\n== References\n\n* [[[knuth84,Knuth 1984]]] Knuth.\n\n[[dup]]\n== Dup\n",
            ),
            ("content/more.adoc", "= More\n\n[[dup]]\n== Dup Too\n"),
            (
                "content/page.adoc",
                "= Page\n\nSee <<knuth84>> and <<dup>>.\n",
            ),
        ],
    );
    run(&site);
    assert_eq!(
        links(&site, "page.html"),
        ["/refs.html#knuth84 [Knuth 1984]", "#dup [dup]"]
    );
}

#[test]
fn a_published_draft_is_a_target() {
    let site = site(
        "drafts",
        &[
            (
                "site.toml",
                "title = \"S\"\nurl_style = \"html\"\npublish_drafts = true\n",
            ),
            ("content/draft.adoc", "= Draft\n:page-draft:\n"),
            ("content/page.adoc", "= Page\n\nxref:draft.adoc[]\n"),
        ],
    );
    run(&site);
    assert_eq!(links(&site, "page.html"), ["/draft.html Draft"]);
}
