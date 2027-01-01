//! Issue #10: the site's own theme, `themes/blueprint`, renders a post, a
//! gig review and a page without errors or double-escaped HTML, and its
//! listing templates render with stub data until #22 gives them Listings.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use asguard_core::config;
use asguard_render::{build::build, layouts::Layouts};
use minijinja::{Error, ErrorKind, State, Value, context, value::Object};

const SITE_TOML: &str = r#"
title = "Fish & Chips"
url_style = "html"
url = "https://example.test"
author = "Ann Author"
timezone = "America/Vancouver"
theme = "themes/blueprint"
html_variant = "semantic"

[extra]
site_title = "Ann's site"
description = "Recipes & reviews"
domain = "example.test"
copyright_from = 1998
page_schema = "article"
open_graph = true
dublin_core = true
theme_switcher = true
categories_on_menu = true
index_templates = { til = "minimal" }
twitter = { card = true, username = "ann" }

[extra.colophon]
title = "About"
content = "<a href=\"/about.html\">Made <span class=\"amp\">&amp;</span> written by a human</a>"

[extra.links]
site = [{ label = "Home", icon = "home", url = "/" }]
social = [{ label = "Mastodon", icon = "mastodon", url = "https://example.social/@ann" }]
other = [{ label = "Blogroll & Links", icon = "globe", url = "/pages/blogroll.html" }]
header = [{ label = "til", icon = "tag", url = "/tag/til.html" }]
"#;

const POST: &str = "= Hello & Goodbye
:page-pubdate: 2022-09-21 19:30
:revdate: 2023-01-02
:page-tags: web, svg
:page-layout: article
:page-extra_css: .lead > p { color: red; }
:description: A \"first\" post & more

Some *bold* text.
";

const REVIEW: &str = "= Review: Sigur Rós
:page-pubdate: 2022-12-10 11:16:58-08:00
:page-gigdate: 2022-05-09 20:00:00-08:00
:page-tags: gig, review
:page-layout: review
:page-artist: Sigur Rós
:page-venue: Orpheum Theatre & Annex
:page-rating: 2
:description: Good, but I didn't feel engaged.

Good.
";

const PAGE: &str = "= Blogroll & Links
:description: Feeds I read.

The feeds.
";

/// Copy `from` into `to`, recursively.
fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A site with the repository's copy of the theme.
fn site(name: &str) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("blueprint-{name}"));
    let _ = fs::remove_dir_all(&site);
    let theme = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/blueprint");
    copy_dir(
        &theme.join("templates"),
        &site.join("themes/blueprint/templates"),
    );
    copy_dir(&theme.join("static"), &site.join("themes/blueprint/static"));
    for (path, text) in [
        ("site.toml", SITE_TOML),
        ("content/posts/hello.adoc", POST),
        ("content/posts/review.adoc", REVIEW),
        ("content/pages/blogroll.adoc", PAGE),
    ] {
        let path = site.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    site
}

fn output(site: &Path, path: &str) -> String {
    fs::read_to_string(site.join("output").join(path)).unwrap()
}

/// Text that only appears when HTML was escaped twice, or HTML that should
/// have been trusted was escaped.
fn double_escaped(html: &str) -> Vec<&'static str> {
    [
        "&amp;amp;",
        "&amp;#",
        "&lt;svg",
        "&lt;span",
        "&lt;a ",
        "&lt;p&gt;",
        "&lt;div",
        "&#x2f;",
    ]
    .into_iter()
    .filter(|fragment| html.contains(fragment))
    .collect()
}

/// The JSON in each `<script type="application/ld+json">` block parses.
fn json_ld_parses(html: &str) {
    for block in html.split("<script type=\"application/ld+json\">").skip(1) {
        let json = &block[..block.find("</script>").unwrap()];
        if let Err(err) = serde_json::from_str::<serde_json::Value>(json) {
            panic!("{err} in {json}");
        }
    }
}

#[test]
fn a_post_a_review_and_a_page_render() {
    let site = site("pages");
    let config = config::load(&site, &[]).unwrap();
    let report = build(&config, &site);
    assert!(report.diagnostics.is_empty(), "{:#?}", report.diagnostics);
    assert_eq!(report.pages, 3);
    assert!(site.join("output/theme/css/main.css").is_file());
    assert!(site.join("output/theme/images/icon_sheet.svg").is_file());

    let post = output(&site, "posts/hello.html");
    assert_eq!(double_escaped(&post), Vec::<&str>::new(), "{post}");
    json_ld_parses(&post);
    for expected in [
        r#"<body class="article">"#,
        "<title>\nHello &amp; Goodbye &middot; Fish &amp; Chips    </title>",
        r#"content="A &quot;first&quot; post &amp; more""#,
        r#"<meta property="og:url" content="https://example.test/posts/hello.html" />"#,
        r#"itemtype="http://schema.org/article""#,
        "<style>.lead > p { color: red; }</style>",
        r#"Wed 21<span class="day_suffix">st</span> September, 2022"#,
        r#"Mon 2<span class="day_suffix">nd</span> January, 2023"#,
        r##"<i class="icon"><svg><use href="#tag" /></svg></i"##,
        "><a>svg</a>",
        r#"<link rel="stylesheet" media="all" href="/theme/css/main.css" />"#,
        r##"<a href="/"><i class="icon"><svg><use href="#home" /></svg></i>Home</a>"##,
        "Blogroll &amp; Links</a",
        r#"<a href="/about.html">Made <span class="amp">&amp;</span> written by a human</a>"#,
        "&copy; 1998-",
        "<strong>bold</strong>",
    ] {
        assert!(post.contains(expected), "missing {expected:?} in:\n{post}");
    }

    let review = output(&site, "posts/review.html");
    assert_eq!(double_escaped(&review), Vec::<&str>::new(), "{review}");
    json_ld_parses(&review);
    for expected in [
        r#"<body class="review">"#,
        r#"<div class="main review">"#,
        "Orpheum Theatre &amp; Annex",
        r#"Mon 9<span class="day_suffix">th</span> May, 2022"#,
        r#"Sat 10<span class="day_suffix">th</span> December, 2022"#,
        "</span>&#8239;2/5",
        "didn&#39;t feel engaged",
    ] {
        assert!(
            review.contains(expected),
            "missing {expected:?} in:\n{review}"
        );
    }
    assert_eq!(review.matches("#star-full").count(), 2);
    assert_eq!(review.matches("#star-empty").count(), 3);

    let page = output(&site, "pages/blogroll.html");
    assert_eq!(double_escaped(&page), Vec::<&str>::new(), "{page}");
    for expected in [
        r#"<body class="page">"#,
        "<h1>Blogroll &amp; Links</h1>",
        r#"<section class="body content">"#,
        r#"<meta name="twitter:description" content="Feeds I read.">"#,
    ] {
        assert!(page.contains(expected), "missing {expected:?} in:\n{page}");
    }
}

/// A stand-in for the paginator page #22 will give listings: the theme calls
/// its methods.
#[derive(Debug)]
struct StubPaginator;

impl Object for StubPaginator {
    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        match key.as_str()? {
            "number" => Some(Value::from(1)),
            "object_list" => Some(Value::from(Vec::<Value>::new())),
            _ => None,
        }
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        _args: &[Value],
    ) -> Result<Value, Error> {
        match method {
            "has_previous" | "has_next" => Ok(Value::from(false)),
            _ => Err(Error::new(ErrorKind::UnknownMethod, method.to_owned())),
        }
    }
}

#[test]
fn listing_templates_render_with_stub_data() {
    let site = site("listings");
    let config = config::load(&site, &[]).unwrap();
    let layouts = Layouts::new(&config, &site);
    for template in [
        "index.html.jinja",
        "archives.html.jinja",
        "period_archives.html.jinja",
        "tags.html.jinja",
        "tag.html.jinja",
        "categories.html.jinja",
        "category.html.jinja",
        "drafts.html.jinja",
        "author.html.jinja",
    ] {
        let context = context! {
            site => context! { title => "S", extra => context! {} },
            page => context! { title => "Listing", url => "/" },
            layout => template.trim_end_matches(".html.jinja"),
            articles_page => Value::from_object(StubPaginator),
            articles_paginator => context! { num_pages => 1 },
        };
        let html = layouts
            .render(template, context)
            .unwrap_or_else(|err| panic!("{template}: {err:#}"));
        assert!(html.contains("<body class="), "{template}:\n{html}");
    }
}
