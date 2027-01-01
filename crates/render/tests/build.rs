//! Issue #9: `asguard build` renders each Page into its layout, with docinfo,
//! and copies the Static Files.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::{config, diagnostics::Severity};
use asguard_render::build::{Report, build};

fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("build-{name}"));
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(site.join("content")).unwrap();
    for (path, text) in files {
        // These tests are about rendering, not URLs, so Pages go to
        // `name.html` (`tests/urls.rs` covers the URL styles).
        let text = if *path == "site.toml" && !text.contains("url_style") {
            format!("url_style = \"html\"\n{text}")
        } else {
            (*text).to_owned()
        };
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

fn output(site: &Path, path: &str) -> String {
    fs::read_to_string(site.join("output").join(path)).unwrap()
}

/// `code place:line` for each diagnostic, with the place relative to `site`.
fn codes(site: &Path, report: &Report) -> Vec<String> {
    report
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let place = diagnostic.place.as_ref().map_or(String::new(), |place| {
                let file = place.file.strip_prefix(site).unwrap_or(&place.file);
                format!(
                    " {}:{}",
                    file.display(),
                    place.line.map_or("-".to_owned(), |line| line.to_string())
                )
            });
            format!("{}{place}", diagnostic.code)
        })
        .collect()
}

#[test]
fn built_in_layout_without_templates() {
    let site = site(
        "built-in",
        &[
            ("site.toml", "title = \"Fish & Chips\"\n"),
            (
                "content/posts/hello.adoc",
                "= Hello & <Welcome>\n:description: A \"first\" post\n\nSome *bold* text.\n",
            ),
        ],
    );
    let report = run(&site);
    assert_eq!(codes(&site, &report), Vec::<String>::new());
    assert_eq!(report.pages, 1);
    let html = output(&site, "posts/hello.html");
    assert!(
        html.contains("<title>Hello &amp; &lt;Welcome&gt; | Fish &amp; Chips</title>"),
        "{html}"
    );
    assert!(html.contains(r#"<meta name="description" content="A &quot;first&quot; post">"#));
    assert!(html.contains("<h1>Hello &amp; &lt;Welcome&gt;</h1>"));
    assert!(
        html.contains("<p>Some <strong>bold</strong> text.</p>"),
        "{html}"
    );
}

#[test]
fn layouts_come_from_the_site_then_the_theme() {
    let base = "<title>{{ page.title }}</title>{% block body %}{% endblock %}";
    let site = site(
        "layouts",
        &[
            ("site.toml", "title = \"S\"\ntheme = \"themes/plain\"\n"),
            // The theme's base and review layout, and the site's own base.
            ("themes/plain/templates/base.jinja", "THEME BASE"),
            (
                "themes/plain/templates/review.jinja",
                "{% extends \"base.jinja\" %}{% block body %}[{{ layout }}] {{ page.attributes.venue }} <a href=\"{{ page.url }}\">{{ page.source }}</a> {{ content }}{% endblock %}",
            ),
            ("templates/base.jinja", base),
            ("templates/page.html", "PAGE {{ page.title }}"),
            (
                "content/gigs/kraftwerk.adoc",
                "= Kraftwerk & Co\n:page-layout: review\n:page-venue: Q.E. Theatre & Hall\n\nLoud.\n",
            ),
            ("content/about.adoc", "= About\n\nMe.\n"),
            // A folder default chooses the layout too.
            ("content/gigs/_attributes.adoc", ":page-layout: review\n"),
            (
                "content/gigs/morcheeba.adoc",
                "= Morcheeba\n:page-venue: Vogue\n\nCalm.\n",
            ),
            (
                "content/missing.adoc",
                "= Missing\n:page-layout: nowhere\n\nText.\n",
            ),
        ],
    );
    let report = run(&site);
    assert_eq!(
        codes(&site, &report),
        ["unknown-layout content/missing.adoc:2"]
    );
    assert_eq!(report.diagnostics[0].severity, Severity::Error);
    assert_eq!(report.pages, 4);
    assert!(
        output(&site, "gigs/morcheeba.html").starts_with("<title>Morcheeba</title>[review] Vogue "),
        "{}",
        output(&site, "gigs/morcheeba.html")
    );
    let review = output(&site, "gigs/kraftwerk.html");
    assert!(
        review.starts_with(
            "<title>Kraftwerk &amp; Co</title>[review] Q.E. Theatre &amp; Hall <a href=\"/gigs/kraftwerk.html\">gigs/kraftwerk.adoc</a> <div class=\"paragraph\">"
        ),
        "{review}"
    );
    assert_eq!(output(&site, "about.html"), "PAGE About");
    // An unknown layout falls back to `page`.
    assert_eq!(output(&site, "missing.html"), "PAGE Missing");
}

#[test]
fn a_broken_template_is_reported_once() {
    let site = site(
        "broken",
        &[
            ("site.toml", "title = \"S\"\n"),
            (
                "templates/page.html",
                "ok\n{{ page.title | nosuchfilter }}\n",
            ),
            ("content/a.adoc", "= A\n"),
            ("content/b.adoc", "= B\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(
        codes(&site, &report),
        ["layout-error templates/page.html:2"]
    );
    assert!(
        report.diagnostics[0].message.contains("nosuchfilter"),
        "{:?}",
        report.diagnostics[0]
    );
    assert_eq!(report.pages, 0);
}

#[test]
fn docinfo_goes_in_head_header_and_footer() {
    let layout =
        "<head>{{ docinfo.head }}</head><body>{{ docinfo.header }}|{{ docinfo.footer }}</body>";
    let site = site(
        "docinfo",
        &[
            ("site.toml", "title = \"S & T\"\n"),
            ("templates/page.html", layout),
            (
                "docinfo/docinfo.html",
                "<meta name=\"site\" content=\"{site-title}\">\n",
            ),
            (
                "docinfo/docinfo-footer.html",
                "<script src=\"/{name}.js\"></script>\n",
            ),
            ("content/shared.adoc", "= Shared\n:name: shared\n"),
            (
                "content/both.adoc",
                "= Both\n:docinfo: shared,private-head\n:name: both\n",
            ),
            ("content/both-docinfo.html", "<meta name=\"private\">\n"),
            (
                "content/both-docinfo-footer.html",
                "not read: private-footer isn't on\n",
            ),
            ("content/none.adoc", "= None\n:docinfo!:\n"),
            (
                "content/raw.adoc",
                "= Raw\n:docinfo: shared-footer, sideways\n:docinfosubs:\n",
            ),
        ],
    );
    let report = run(&site);
    assert_eq!(codes(&site, &report), ["docinfo-value content/raw.adoc:2"]);
    assert_eq!(report.pages, 4);
    // `{site-title}` is replaced with the attribute's value, which is HTML
    // as written, as in Asciidoctor.
    assert_eq!(
        output(&site, "shared.html"),
        "<head><meta name=\"site\" content=\"S & T\">\n</head><body>|<script src=\"/shared.js\"></script>\n</body>"
    );
    assert_eq!(
        output(&site, "both.html"),
        "<head><meta name=\"private\">\n\n<meta name=\"site\" content=\"S & T\">\n</head><body>|<script src=\"/both.js\"></script>\n</body>"
    );
    assert_eq!(output(&site, "none.html"), "<head></head><body>|</body>");
    assert_eq!(
        output(&site, "raw.html"),
        "<head></head><body>|<script src=\"/{name}.js\"></script>\n</body>"
    );
    // Private docinfo is a Partial, so it isn't published.
    assert!(!site.join("output/both-docinfo.html").exists());
}

#[cfg(unix)]
#[test]
fn docinfo_outside_the_site_is_refused() {
    let site = site(
        "docinfo-outside",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("templates/page.html", "[{{ docinfo.head }}]"),
            ("content/a.adoc", "= A\n"),
        ],
    );
    let outside = site.with_file_name("build-docinfo-outside-secret.html");
    fs::write(&outside, "secret").unwrap();
    fs::create_dir_all(site.join("docinfo")).unwrap();
    std::os::unix::fs::symlink(&outside, site.join("docinfo/docinfo.html")).unwrap();
    let report = run(&site);
    assert_eq!(
        codes(&site, &report),
        ["docinfo-outside docinfo/docinfo.html:-"]
    );
    assert_eq!(output(&site, "a.html"), "[]");
}

#[cfg(unix)]
#[test]
fn templates_outside_the_site_are_refused() {
    use std::os::unix::fs::symlink;

    let site = site(
        "templates-outside",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("shared/page.html", "inside [{{ content }}]"),
            ("content/a.adoc", "= A\n\nText.\n"),
        ],
    );
    // A symlink that stays inside the Site Directory is fine.
    fs::create_dir_all(site.join("templates")).unwrap();
    symlink(
        site.join("shared/page.html"),
        site.join("templates/page.html"),
    )
    .unwrap();
    let report = run(&site);
    assert_eq!(codes(&site, &report), Vec::<String>::new());
    assert!(output(&site, "a.html").starts_with("inside ["));

    // A template file that leads outside isn't read.
    let outside = site.with_file_name("build-templates-outside-secret");
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("page.html"), "secret").unwrap();
    fs::remove_file(site.join("templates/page.html")).unwrap();
    fs::remove_dir_all(site.join("output")).unwrap();
    symlink(outside.join("page.html"), site.join("templates/page.html")).unwrap();
    let report = run(&site);
    assert_eq!(
        codes(&site, &report),
        ["layout-error templates/page.html:-"]
    );
    assert!(
        report.diagnostics[0]
            .message
            .contains("leads outside the site directory through a symlink"),
        "{}",
        report.diagnostics[0].message
    );
    assert_eq!(report.pages, 0);
    assert!(!site.join("output/a.html").exists());

    // So does one in a `templates` folder that is itself a symlink.
    fs::remove_dir_all(site.join("templates")).unwrap();
    symlink(&outside, site.join("templates")).unwrap();
    let report = run(&site);
    assert_eq!(
        codes(&site, &report),
        ["layout-error templates/page.html:-"]
    );
}

#[cfg(unix)]
#[test]
fn a_theme_outside_the_site_is_a_config_error() {
    let site = site("theme-outside", &[("content/a.adoc", "= A\n")]);
    let outside = site.with_file_name("build-theme-outside-theme");
    fs::create_dir_all(outside.join("templates")).unwrap();
    fs::create_dir_all(site.join("themes")).unwrap();
    std::os::unix::fs::symlink(&outside, site.join("themes/blueprint")).unwrap();
    fs::write(
        site.join("site.toml"),
        "url_style = \"html\"\ntitle = \"S\"\ntheme = \"themes/blueprint\"\n",
    )
    .unwrap();
    let err = config::load(&site, &[]).unwrap_err().to_string();
    assert!(
        err.contains(
            "the theme folder `themes/blueprint` leads outside the site directory through a symlink"
        ),
        "{err}"
    );
}

#[test]
fn static_files_are_copied_once() {
    let site = site(
        "static",
        &[
            ("site.toml", "title = \"S\"\nstatic = [\"images\"]\n"),
            ("templates/page.html", "{{ content }}"),
            ("content/images/logo.svg", "<svg/>"),
            ("content/images/notes.adoc", "= Not a Page\n"),
            ("content/pages/cv.html", "<p>CV</p>"),
            ("content/pages/cv.adoc", "= CV\n\nText.\n"),
            ("content/_include.adoc", "Included.\n"),
            ("content/index.adoc", "= Home\n\ninclude::_include.adoc[]\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(
        codes(&site, &report),
        ["output-collision content/pages/cv.html:-"]
    );
    assert_eq!((report.pages, report.copied, report.unchanged), (2, 2, 0));
    assert_eq!(output(&site, "images/logo.svg"), "<svg/>");
    assert_eq!(output(&site, "images/notes.adoc"), "= Not a Page\n");
    assert!(output(&site, "index.html").contains("Included."));
    assert!(output(&site, "pages/cv.html").contains("Text."));
    assert!(!site.join("output/_include.html").exists());

    let report = run(&site);
    assert_eq!((report.pages, report.copied, report.unchanged), (2, 0, 2));
    fs::write(site.join("content/images/logo.svg"), "<svg></svg>").unwrap();
    let report = run(&site);
    assert_eq!((report.copied, report.unchanged), (1, 1));
    assert_eq!(output(&site, "images/logo.svg"), "<svg></svg>");
}

#[cfg(feature = "highlighting")]
#[test]
fn highlight_css_is_written_for_class_highlighting() {
    let site = site(
        "highlight",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("templates/page.html", "{{ site.highlight_css }}"),
            ("content/a.adoc", "= A\n"),
            ("content/b.adoc", "= B\n:highlight-style: dracula\n"),
            (
                "content/c.adoc",
                "= C\n:highlight-style: dracula\n:highlight-css: inline\n",
            ),
        ],
    );
    let report = run(&site);
    assert_eq!(
        codes(&site, &report),
        ["highlight-style-mismatch content/b.adoc:2"]
    );
    assert_eq!(output(&site, "a.html"), "/acdc-highlight.css");
    let css = output(&site, "acdc-highlight.css");
    assert!(css.contains(".syntax-1 {"), "{css}");

    fs::write(
        site.join("site.toml"),
        "url_style = \"html\"\ntitle = \"S\"\n[attributes]\nhighlight-css = \"inline\"\n",
    )
    .unwrap();
    fs::remove_dir_all(site.join("output")).unwrap();
    let report = run(&site);
    assert_eq!(codes(&site, &report), Vec::<String>::new());
    assert_eq!(output(&site, "a.html"), "");
    assert!(!site.join("output/acdc-highlight.css").exists());
}

#[test]
fn theme_assets_are_copied_to_theme() {
    let site = site(
        "theme-assets",
        &[
            (
                "site.toml",
                "title = \"S\"\ntheme = \"themes/plain\"\nstatic = [\"theme\"]\n",
            ),
            ("themes/plain/templates/page.html", "{{ content }}"),
            ("themes/plain/static/css/main.css", "body {}"),
            ("themes/plain/static/css/print.css", "@media print {}"),
            ("themes/plain/static/images/icons.svg", "<svg/>"),
            // The site's own file replaces the theme's, without an error.
            ("content/theme/css/print.css", "/* the site's */"),
            ("content/a.adoc", "= A\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(codes(&site, &report), Vec::<String>::new());
    assert_eq!((report.pages, report.copied, report.unchanged), (1, 3, 0));
    assert_eq!(output(&site, "theme/css/main.css"), "body {}");
    assert_eq!(output(&site, "theme/images/icons.svg"), "<svg/>");
    assert_eq!(output(&site, "theme/css/print.css"), "/* the site's */");
    let report = run(&site);
    assert_eq!((report.copied, report.unchanged), (0, 3));
}

#[cfg(unix)]
#[test]
fn theme_asset_symlinks_outside_the_site_are_skipped() {
    let site = site(
        "theme-asset-outside",
        &[
            ("site.toml", "title = \"S\"\ntheme = \"themes/plain\"\n"),
            ("themes/plain/templates/page.html", "{{ content }}"),
            ("themes/plain/static/css/main.css", "body {}"),
            ("content/a.adoc", "= A\n"),
        ],
    );
    let outside = site.with_file_name("build-theme-asset-outside-secret.css");
    fs::write(&outside, "secret").unwrap();
    std::os::unix::fs::symlink(&outside, site.join("themes/plain/static/css/secret.css")).unwrap();
    let report = run(&site);
    assert_eq!(
        codes(&site, &report),
        ["theme-symlink themes/plain/static/css/secret.css:-"]
    );
    assert_eq!(report.copied, 1);
    assert!(!site.join("output/theme/css/secret.css").exists());
}

#[test]
fn site_extra_and_filters_reach_layouts() {
    let site = site(
        "extra",
        &[
            (
                "site.toml",
                concat!(
                    "title = \"S\"\nurl = \"https://example.test\"\nauthor = \"Ann\"\n",
                    "timezone = \"America/Vancouver\"\n",
                    "[extra]\ntagline = \"Fish & chips\"\n",
                    "links = [{ label = \"Home\", url = \"/\" }]\n",
                ),
            ),
            (
                "templates/page.html",
                concat!(
                    "{{ site.extra.tagline }}|{{ site.extra.links[0].label }}|",
                    "[{{ site.extra.missing.deeper.still }}]|{{ site.author }}|",
                    "{{ page.pubdate|date(\"%a %-d %B %Y\") }}|",
                    "{{ page.pubdate|date(\"%-d\")|ordinal }}|",
                    "{{ page.url|absolute_url }}|{{ page.title|tojson }}|",
                    "{{ site.build_date|date(\"%Y\")|length }}",
                ),
            ),
            (
                "content/a.adoc",
                "= A \"quoted\" & <b>\n:page-pubdate: 2022-09-21 19:30\n",
            ),
        ],
    );
    let report = run(&site);
    assert_eq!(codes(&site, &report), Vec::<String>::new());
    assert_eq!(
        output(&site, "a.html"),
        concat!(
            "Fish &amp; chips|Home|[]|Ann|Wed 21 September 2022|st|",
            "https://example.test/a.html|",
            r#""A \"quoted\" \u0026 \u003cb\u003e"|4"#,
        )
    );
}

#[test]
fn the_semantic_html_variant() {
    let files = [
        ("templates/page.html", "{{ content }}"),
        ("content/a.adoc", "= A\n\nNOTE: Careful.\n"),
    ];
    let site = site("semantic", &files);
    fs::write(
        site.join("site.toml"),
        "url_style = \"html\"\ntitle = \"S\"\nhtml_variant = \"semantic\"\n",
    )
    .unwrap();
    let report = run(&site);
    assert_eq!(codes(&site, &report), Vec::<String>::new());
    assert!(
        output(&site, "a.html").contains("<aside"),
        "{}",
        output(&site, "a.html")
    );

    fs::write(
        site.join("site.toml"),
        "url_style = \"html\"\ntitle = \"S\"\n",
    )
    .unwrap();
    run(&site);
    assert!(
        !output(&site, "a.html").contains("<aside"),
        "{}",
        output(&site, "a.html")
    );
}

#[test]
fn layouts_can_end_in_html_jinja_html_or_jinja() {
    let site = site(
        "extensions",
        &[
            ("site.toml", "title = \"S\"\ntheme = \"themes/plain\"\n"),
            ("templates/page.html.jinja", "HTML.JINJA {{ page.title }}"),
            ("templates/page.html", "HTML"),
            ("templates/page.jinja", "JINJA"),
            ("templates/review.html", "REVIEW {{ page.title }}"),
            ("templates/review.jinja", "JINJA"),
            ("templates/gig.jinja", "GIG {{ page.title }}"),
            // One of each in different folders isn't a duplicate: the site's
            // template replaces the Theme's.
            ("themes/plain/templates/gig.html.jinja", "THEME GIG"),
            ("content/a.adoc", "= A & B\n"),
            ("content/b.adoc", "= B & C\n:page-layout: review\n"),
            ("content/c.adoc", "= C & D\n:page-layout: gig\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(
        codes(&site, &report),
        [
            "duplicate-layout templates/page.html.jinja:-",
            "duplicate-layout templates/review.html:-",
        ]
    );
    assert_eq!(
        report.diagnostics[0].message,
        "`page.html.jinja`, `page.html` and `page.jinja` are all layout `page`, so `page.html.jinja` is used"
    );
    assert_eq!(
        report.diagnostics[1].message,
        "`review.html` and `review.jinja` are both layout `review`, so `review.html` is used"
    );
    // The first of `.html.jinja`, `.html` and `.jinja` wins, and all three
    // escape for HTML.
    assert_eq!(output(&site, "a.html"), "HTML.JINJA A &amp; B");
    assert_eq!(output(&site, "b.html"), "REVIEW B &amp; C");
    assert_eq!(output(&site, "c.html"), "GIG C &amp; D");
}

#[test]
fn drafts_are_written_only_when_drafts_are_published() {
    let files = [
        ("templates/page.html", "{{ page.title }}"),
        ("content/done.adoc", "= Done\n"),
        // A Draft's problems are still reported.
        (
            "content/wip.adoc",
            "= WIP\n:page-draft:\n:page-layout: nowhere\n\nSoon.\n",
        ),
        // Unlisted Pages are written.
        ("content/404.adoc", "= Not Found\n:page-unlisted:\n"),
    ];
    let site = site("drafts", &files);
    fs::write(
        site.join("site.toml"),
        "url_style = \"html\"\ntitle = \"S\"\n",
    )
    .unwrap();
    let report = run(&site);
    assert_eq!(codes(&site, &report), ["unknown-layout content/wip.adoc:3"]);
    assert_eq!((report.pages, report.drafts), (2, 1));
    assert!(!site.join("output/wip.html").exists());
    assert_eq!(output(&site, "404.html"), "Not Found");

    fs::write(
        site.join("site.toml"),
        "url_style = \"html\"\ntitle = \"S\"\npublish_drafts = true\n",
    )
    .unwrap();
    let report = run(&site);
    assert_eq!((report.pages, report.drafts), (3, 0));
    assert_eq!(output(&site, "wip.html"), "WIP");
}

#[test]
fn unchanged_pages_are_not_rewritten() {
    let site = site(
        "unchanged",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("content/a.adoc", "= A\n\nOne.\n"),
            ("content/b.adoc", "= B\n\nTwo.\n"),
        ],
    );
    run(&site);
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    for page in ["a.html", "b.html"] {
        fs::File::options()
            .write(true)
            .open(site.join("output").join(page))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    fs::write(site.join("content/b.adoc"), "= B\n\nTwo, changed.\n").unwrap();
    let report = run(&site);
    assert_eq!(report.pages, 2);
    let modified = |page: &str| {
        fs::metadata(site.join("output").join(page))
            .unwrap()
            .modified()
            .unwrap()
    };
    assert_eq!(modified("a.html"), old);
    assert_ne!(modified("b.html"), old);
    assert!(output(&site, "b.html").contains("Two, changed."));
}
