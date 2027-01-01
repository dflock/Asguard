//! Issue #19: Collections and their permalinks.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::config;
use asguard_render::build::{Report, build, index};

fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("collections-{name}"));
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(site.join("content")).unwrap();
    for (path, text) in files {
        let path = site.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    site
}

/// The blog as the author's site has it.
const BLOG: &str = "\
title = \"S\"
timezone = \"America/Vancouver\"
url_style = \"html\"

[collections.blog]
folder = \"posts\"
permalink = \"/blog/{year}/{month}/{day}/{slug}/\"
";

fn indexed(site: &Path) -> Report {
    index(&config::load(site, &[]).unwrap(), site)
}

/// `code file: message` for each diagnostic, with the file relative to the
/// site.
fn diagnostics(site: &Path, report: &Report) -> Vec<String> {
    report
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let file = diagnostic.place.as_ref().map_or(String::new(), |place| {
                format!(
                    " {}",
                    place
                        .file
                        .strip_prefix(site)
                        .unwrap_or(&place.file)
                        .display()
                )
            });
            format!("{}{file}: {}", diagnostic.code, diagnostic.message)
        })
        .collect()
}

/// Each Page's source and URL.
fn urls(report: &Report) -> Vec<(String, String)> {
    report
        .site
        .pages
        .iter()
        .map(|page| (page.source.display().to_string(), page.url.clone()))
        .collect()
}

#[test]
fn posts_take_the_permalink_with_the_day_as_written() {
    let site = site(
        "permalinks",
        &[
            ("site.toml", BLOG),
            // The 3rd in Vancouver, but written as the 4th.
            (
                "content/posts/utc.adoc",
                "= U\n:page-pubdate: 2024-01-04 00:32:59+00:00\n",
            ),
            (
                "content/posts/tech/slugged.adoc",
                "= S\n:page-pubdate: 2022-09-21 22:30:00-07:00\n:page-slug: my-slug\n",
            ),
            ("content/posts/2024-05-08-prefixed.adoc", "= P\n"),
            ("content/pages/about.adoc", "= About\n"),
        ],
    );
    let report = indexed(&site);
    assert_eq!(diagnostics(&site, &report), Vec::<String>::new());
    let expected = [
        ("pages/about.adoc", "/pages/about.html"),
        (
            "posts/2024-05-08-prefixed.adoc",
            "/blog/2024/05/08/prefixed/",
        ),
        ("posts/tech/slugged.adoc", "/blog/2022/09/21/my-slug/"),
        ("posts/utc.adoc", "/blog/2024/01/04/utc/"),
    ]
    .map(|(source, url)| (source.to_owned(), url.to_owned()));
    assert_eq!(urls(&report), expected);
}

#[test]
fn the_site_model_keeps_a_collection_newest_first() {
    let site = site(
        "sorted",
        &[
            ("site.toml", BLOG),
            ("content/posts/a.adoc", "= A\n:page-pubdate: 2020-01-01\n"),
            ("content/posts/b.adoc", "= B\n:page-pubdate: 2024-01-01\n"),
            ("content/posts/c.adoc", "= C\n:page-pubdate: 2022-01-01\n"),
            (
                "content/posts/d.adoc",
                "= D\n:page-draft:\n:page-draftdate: 2025-01-01\n",
            ),
            ("content/e.adoc", "= Not in the blog\n"),
        ],
    );
    let report = indexed(&site);
    assert_eq!(diagnostics(&site, &report), Vec::<String>::new());
    let order: Vec<String> = report
        .site
        .collection("blog")
        .map(|page| page.source.display().to_string())
        .collect();
    // The Draft has no pubdate, so it comes after the dated Pages.
    assert_eq!(
        order,
        [
            "posts/b.adoc",
            "posts/c.adoc",
            "posts/a.adoc",
            "posts/d.adoc"
        ]
    );
    let d = report.site.page(Path::new("posts/d.adoc")).unwrap();
    assert_eq!(d.url, "/blog/2025/01/01/d/");
    let e = report.site.page(Path::new("e.adoc")).unwrap();
    assert_eq!(e.meta.collection, None);
}

#[test]
fn an_undated_post_is_an_error() {
    let site = site(
        "undated",
        &[
            ("site.toml", BLOG),
            (
                "content/posts/dated.adoc",
                "= D\n:page-pubdate: 2024-01-01\n",
            ),
            ("content/posts/undated.adoc", "= U\n"),
        ],
    );
    let report = indexed(&site);
    assert_eq!(
        diagnostics(&site, &report),
        [
            "undated-page content/posts/undated.adoc: this Page has no URL: the `blog` Collection's `permalink` uses the date, and this Page has none"
        ]
    );
    assert!(report.diagnostics[0].advice.is_some());
    assert_eq!(report.site.collection("blog").count(), 1);
}

#[test]
fn xrefs_and_templates_see_the_permalink_and_the_collection() {
    let site = site(
        "rendered",
        &[
            ("site.toml", BLOG),
            (
                "content/posts/hello.adoc",
                "= Hello\n:page-pubdate: 2024-01-04 00:32:59+00:00\n\nHi.\n",
            ),
            (
                "content/index.adoc",
                "= Home\n\nSee xref:posts/hello.adoc[].\n",
            ),
            (
                "templates/page.html",
                "[{{ page.collection }}] {{ content }}",
            ),
        ],
    );
    let report = build(&config::load(&site, &[]).unwrap(), &site);
    assert_eq!(diagnostics(&site, &report), Vec::<String>::new());
    let post = fs::read_to_string(site.join("output/blog/2024/01/04/hello/index.html")).unwrap();
    assert!(post.starts_with("[blog] "), "{post}");
    let home = fs::read_to_string(site.join("output/index.html")).unwrap();
    assert!(home.starts_with("[] "), "{home}");
    assert!(home.contains(r#"href="/blog/2024/01/04/hello/""#), "{home}");
}

#[test]
fn a_collection_folder_must_exist() {
    let site = site(
        "missing-folder",
        &[(
            "site.toml",
            "title = \"S\"\n[collections.blog]\nfolder = \"post\"\npermalink = \"/{slug}\"\n",
        )],
    );
    let err = config::load(&site, &[]).unwrap_err().to_string();
    assert!(
        err.contains("`collections.blog.folder`: `post` isn't a folder in the content folder"),
        "{err}"
    );
}
