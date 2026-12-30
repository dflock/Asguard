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
            ("themes/plain/templates/base.html.j2", "THEME BASE"),
            (
                "themes/plain/templates/review.html.j2",
                "{% extends \"base.html.j2\" %}{% block body %}[{{ layout }}] {{ page.attributes.venue }} <a href=\"{{ page.url }}\">{{ page.source }}</a> {{ content }}{% endblock %}",
            ),
            ("templates/base.html.j2", base),
            ("templates/page.html", "PAGE {{ page.title }}"),
            (
                "content/gigs/kraftwerk.adoc",
                "= Kraftwerk\n:page-layout: review\n:page-venue: Q.E. Theatre & Hall\n\nLoud.\n",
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
            "<title>Kraftwerk</title>[review] Q.E. Theatre &amp; Hall <a href=\"/gigs/kraftwerk.html\">gigs/kraftwerk.adoc</a> <div class=\"paragraph\">"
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
        "title = \"S\"\n[attributes]\nhighlight-css = \"inline\"\n",
    )
    .unwrap();
    fs::remove_dir_all(site.join("output")).unwrap();
    let report = run(&site);
    assert_eq!(codes(&site, &report), Vec::<String>::new());
    assert_eq!(output(&site, "a.html"), "");
    assert!(!site.join("output/acdc-highlight.css").exists());
}
