use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use super::{Pattern, Url, UrlRules, UrlStyle, check_static_url};
use crate::meta::PageMeta;

fn meta(slug: &str, attributes: &[(&str, &str)]) -> PageMeta {
    PageMeta {
        title: None,
        authors: Vec::new(),
        slug: slug.to_owned(),
        description: None,
        keywords: Vec::new(),
        tags: Vec::new(),
        draftdate: None,
        pubdate: None,
        revdate: None,
        revnumber: None,
        revremark: None,
        draft: false,
        unlisted: false,
        attributes: attributes
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    }
}

fn rules(style: UrlStyle, page_url: &str, static_urls: &[(&str, &str)]) -> UrlRules {
    let static_urls: BTreeMap<String, String> = static_urls
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    UrlRules::new(style, page_url, &static_urls).unwrap()
}

fn url(href: &str, output: &str) -> Url {
    Url {
        href: href.to_owned(),
        output: PathBuf::from(output),
    }
}

/// `source` with its file stem as the slug.
fn page(rules: &UrlRules, source: &str) -> Url {
    let stem = Path::new(source).file_stem().unwrap().to_str().unwrap();
    rules.page(Path::new(source), &meta(stem, &[])).unwrap()
}

#[test]
fn each_style_ends_a_url_its_own_way() {
    let cases = [
        (
            UrlStyle::Indexify,
            ("/guide/install/", "guide/install/index.html"),
            ("/about/", "about/index.html"),
        ),
        (
            UrlStyle::Html,
            ("/guide/install.html", "guide/install.html"),
            ("/about.html", "about.html"),
        ),
        (
            UrlStyle::Drop,
            ("/guide/install", "guide/install.html"),
            ("/about", "about.html"),
        ),
    ];
    for (style, nested, top) in cases {
        let rules = rules(style, super::DEFAULT_PAGE_URL, &[]);
        assert_eq!(page(&rules, "guide/install.adoc"), url(nested.0, nested.1));
        // A top-level Page has an empty `{folder}`.
        assert_eq!(page(&rules, "about.adoc"), url(top.0, top.1));
    }
}

#[test]
fn index_is_its_folder_in_every_style() {
    for style in [UrlStyle::Indexify, UrlStyle::Html, UrlStyle::Drop] {
        let rules = rules(style, super::DEFAULT_PAGE_URL, &[]);
        assert_eq!(
            page(&rules, "guide/index.adoc"),
            url("/guide/", "guide/index.html")
        );
        assert_eq!(page(&rules, "index.adoc"), url("/", "index.html"));
    }
}

#[test]
fn an_explicit_ending_wins_over_the_style() {
    let slash = rules(UrlStyle::Html, "/blog/{slug}/", &[]);
    assert_eq!(
        page(&slash, "posts/hello.adoc"),
        url("/blog/hello/", "blog/hello/index.html")
    );
    let html = rules(UrlStyle::Indexify, "/pages/{slug}.html", &[]);
    assert_eq!(
        page(&html, "pages/about.adoc"),
        url("/pages/about.html", "pages/about.html")
    );
}

#[test]
fn placeholders_come_from_the_page() {
    let rules = rules(UrlStyle::Html, "/{folder}/{slug}", &[]);
    // Pelican's `/pages/{slug}.html`, with `:page-slug:`.
    assert_eq!(
        rules
            .page(Path::new("pages/site_stats.adoc"), &meta("stats", &[]))
            .unwrap(),
        url("/pages/stats.html", "pages/stats.html")
    );
    let by_attribute =
        super::UrlRules::new(UrlStyle::Html, "/people/{Github}", &BTreeMap::new()).unwrap();
    assert_eq!(
        by_attribute
            .page(
                Path::new("thanks.adoc"),
                &meta("thanks", &[("github", "sharkdp")])
            )
            .unwrap(),
        url("/people/sharkdp.html", "people/sharkdp.html")
    );
    assert_eq!(
        by_attribute
            .page(Path::new("thanks.adoc"), &meta("thanks", &[]))
            .unwrap_err(),
        "`page_url` uses `{github}`, but this Page doesn't set `:page-github:`"
    );
    assert_eq!(
        rules
            .page(Path::new("x.adoc"), &meta("../up", &[]))
            .unwrap_err(),
        "the URL `/../up` has an empty, `.` or `..` segment"
    );
}

#[test]
fn urls_are_percent_encoded_but_output_paths_are_not() {
    let rules = rules(UrlStyle::Indexify, super::DEFAULT_PAGE_URL, &[]);
    assert_eq!(
        rules.static_file(Path::new("files/Duncan Lock's CV.pdf")).0,
        url(
            "/files/Duncan%20Lock's%20CV.pdf",
            "files/Duncan Lock's CV.pdf"
        )
    );
    assert_eq!(
        page(&rules, "music/sigur-rós.adoc"),
        url("/music/sigur-r%C3%B3s/", "music/sigur-rós/index.html")
    );
}

#[test]
fn bad_patterns_are_refused() {
    for (pattern, message) in [
        ("{slug}", "`{slug}` must start with `/`"),
        ("/{slug", "`/{slug` has a `{` with no `}`"),
        ("/slug}", "`/slug}` has a `}` with no `{`"),
        (
            "/{a b}",
            "`{a b}` in `/{a b}` isn't a placeholder: use letters, digits, `-` and `_`",
        ),
        (
            "/{year}/{slug}",
            "`{year}` is for a Collection's permalink, which Asguard doesn't support yet",
        ),
    ] {
        assert_eq!(Pattern::new(pattern).unwrap_err(), message, "{pattern}");
    }
}

#[test]
fn static_urls_remap_files_and_folders() {
    let rules = rules(
        UrlStyle::Indexify,
        super::DEFAULT_PAGE_URL,
        &[
            ("extras/", "/"),
            ("extras/keybase.txt", "/.well-known/keybase.txt"),
        ],
    );
    let remap = |source: &str| {
        let (url, key) = rules.static_file(Path::new(source));
        (url.href, key.map(str::to_owned))
    };
    assert_eq!(
        remap("extras/robots.txt"),
        ("/robots.txt".to_owned(), Some("extras/".to_owned()))
    );
    // The most specific entry wins.
    assert_eq!(
        remap("extras/keybase.txt"),
        (
            "/.well-known/keybase.txt".to_owned(),
            Some("extras/keybase.txt".to_owned())
        )
    );
    // A folder entry doesn't match a folder that only starts the same way.
    assert_eq!(
        remap("extrasfoo/a.txt"),
        ("/extrasfoo/a.txt".to_owned(), None)
    );
    assert_eq!(remap("images/a.png"), ("/images/a.png".to_owned(), None));
}

#[test]
fn bad_static_urls_are_refused() {
    assert!(check_static_url("extras/", "/").is_ok());
    assert!(check_static_url("extras/a.txt", "/b/a.txt").is_ok());
    for (from, to) in [
        ("/extras/a.txt", "/a.txt"),
        ("../a.txt", "/a.txt"),
        ("extras/a.txt", "a.txt"),
        ("extras/", "/a.txt"),
        ("extras/a.txt", "/x/"),
        ("extras/a.txt", "/../a.txt"),
    ] {
        assert!(check_static_url(from, to).is_err(), "{from} = {to}");
    }
}
