use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use jiff::civil::date;

use super::{PageUrlError, Pattern, Url, UrlRules, UrlStyle, check_static_url};
use crate::{
    collections::{Collection, SortKey},
    meta::PageMeta,
};

fn meta(slug: &str, attributes: &[(&str, &str)]) -> PageMeta {
    PageMeta {
        title: None,
        authors: Vec::new(),
        slug: slug.to_owned(),
        description: None,
        keywords: Vec::new(),
        tags: Vec::new(),
        written_tags: Vec::new(),
        tag_slugs: Vec::new(),
        category: None,
        written_category: None,
        category_slug: None,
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
        collection: None,
        url_date: None,
    }
}

fn rules(style: UrlStyle, page_url: &str, static_urls: &[(&str, &str)]) -> UrlRules {
    let static_urls: BTreeMap<String, String> = static_urls
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    UrlRules::new(style, page_url, &static_urls, &BTreeMap::new()).unwrap()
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
    let by_attribute = UrlRules::new(
        UrlStyle::Html,
        "/people/{Github}",
        &BTreeMap::new(),
        &BTreeMap::new(),
    )
    .unwrap();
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
            .unwrap_err()
            .to_string(),
        "`page_url` uses `{github}`, but this Page doesn't set `:page-github:`"
    );
    assert_eq!(
        rules
            .page(Path::new("x.adoc"), &meta("../up", &[]))
            .unwrap_err()
            .to_string(),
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
            "`{year}` only works in a Collection's `permalink`",
        ),
        (
            "/{Collection}/{slug}",
            "`{collection}` only works in a Collection's `permalink`",
        ),
    ] {
        assert_eq!(Pattern::new(pattern).unwrap_err(), message, "{pattern}");
    }
    assert!(Pattern::permalink("/{collection}/{year}/{slug}").is_ok());
}

/// The blog, as the author's site has it, in `style`.
fn blog(style: UrlStyle, permalink: &str) -> UrlRules {
    let collections = BTreeMap::from([(
        "blog".to_owned(),
        Collection {
            folder: "posts".to_owned(),
            permalink: permalink.to_owned(),
            sort: SortKey::Pubdate,
        },
    )]);
    UrlRules::new(style, "/{folder}/{slug}", &BTreeMap::new(), &collections).unwrap()
}

/// A Page in the blog, dated as written.
fn post(slug: &str, written: Option<jiff::civil::Date>) -> PageMeta {
    PageMeta {
        collection: Some("blog".to_owned()),
        url_date: written,
        ..meta(slug, &[])
    }
}

#[test]
fn a_collection_page_uses_the_permalink_and_its_date() {
    let rules = blog(UrlStyle::Html, "/blog/{year}/{month}/{day}/{slug}/");
    assert_eq!(
        rules
            .page(
                Path::new("posts/hello.adoc"),
                &post("hello-world", Some(date(2024, 1, 4)))
            )
            .unwrap(),
        url(
            "/blog/2024/01/04/hello-world/",
            "blog/2024/01/04/hello-world/index.html"
        )
    );
    // Outside the Collection, `page_url` still applies.
    assert_eq!(
        page(&rules, "pages/about.adoc"),
        url("/pages/about.html", "pages/about.html")
    );
}

#[test]
fn in_a_collection_folder_is_below_the_collections_folder() {
    let rules = blog(UrlStyle::Indexify, "/{collection}/{folder}/{slug}");
    let url = |source: &str| {
        rules
            .page(Path::new(source), &post("p", None))
            .unwrap()
            .href
    };
    assert_eq!(url("posts/tech/rust/p.adoc"), "/blog/tech/rust/p/");
    assert_eq!(url("posts/p.adoc"), "/blog/p/");
}

#[test]
fn a_dated_permalink_needs_a_date() {
    let rules = blog(UrlStyle::Indexify, "/blog/{year}/{slug}");
    assert_eq!(
        rules
            .page(Path::new("posts/p.adoc"), &post("p", None))
            .unwrap_err(),
        PageUrlError::Undated {
            collection: "blog".to_owned()
        }
    );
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
