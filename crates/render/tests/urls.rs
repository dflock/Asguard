//! Issue #13: URLs for Pages and Static Files in `asguard build`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::config;
use asguard_render::{
    HIGHLIGHT_CSS,
    build::{Report, build},
};

fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("urls-{name}"));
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

/// Every file in the Output Folder, `/`-separated and sorted, apart from
/// the highlight stylesheet, which only some feature sets write.
fn written(site: &Path) -> Vec<String> {
    let output = site.join("output");
    let mut files: Vec<String> = walk(&output)
        .iter()
        .map(|file| {
            file.strip_prefix(&output)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .filter(|file| file != HIGHLIGHT_CSS)
        .collect();
    files.sort();
    files
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else {
            files.push(path);
        }
    }
    files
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

#[test]
fn pelicans_urls_for_the_authors_site() {
    let site = site(
        "pelican",
        &[
            (
                "site.toml",
                r#"title = "S"
url_style = "html"
static = ["extras", "files"]

[static_urls]
"extras/" = "/"
"extras/keybase.txt" = "/.well-known/keybase.txt"
"#,
            ),
            ("content/index.adoc", "= Home\n"),
            ("content/pages/about.adoc", "= About\n"),
            (
                "content/pages/site_stats.adoc",
                "= Stats\n:page-slug: stats\n",
            ),
            ("content/extras/robots.txt", "User-agent: *\n"),
            ("content/extras/keybase.txt", "keybase\n"),
            ("content/files/My CV.pdf", "pdf"),
        ],
    );
    let report = run(&site);
    assert_eq!(diagnostics(&site, &report), Vec::<String>::new());
    assert_eq!(
        written(&site),
        [
            ".well-known/keybase.txt",
            "files/My CV.pdf",
            "index.html",
            "pages/about.html",
            "pages/stats.html",
            "robots.txt",
        ]
    );
    let urls: Vec<(&str, &str)> = report
        .site
        .pages
        .iter()
        .map(|page| (page.source.to_str().unwrap(), page.url.as_str()))
        .collect();
    assert_eq!(
        urls,
        [
            ("index.adoc", "/"),
            ("pages/about.adoc", "/pages/about.html"),
            ("pages/site_stats.adoc", "/pages/stats.html"),
        ]
    );
    let statics: Vec<&str> = report
        .site
        .static_files
        .iter()
        .map(|file| file.url.as_str())
        .collect();
    assert_eq!(
        statics,
        [
            "/.well-known/keybase.txt",
            "/robots.txt",
            "/files/My%20CV.pdf"
        ]
    );
}

#[test]
fn the_default_is_indexify() {
    let site = site(
        "indexify",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("content/index.adoc", "= Home\n"),
            ("content/guide/index.adoc", "= Guide\n"),
            ("content/guide/install.adoc", "= Install\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(diagnostics(&site, &report), Vec::<String>::new());
    assert_eq!(
        written(&site),
        ["guide/index.html", "guide/install/index.html", "index.html"]
    );
}

#[test]
fn two_sources_with_one_url_is_an_error_naming_both() {
    let site = site(
        "collisions",
        &[
            ("site.toml", "title = \"S\"\nurl_style = \"html\"\n"),
            ("content/a.adoc", "= A\n:page-slug: same\n"),
            ("content/b.adoc", "= B\n:page-slug: same\n"),
            ("content/same.html", "<p>static</p>"),
            // A Draft that isn't published claims nothing.
            ("content/c.adoc", "= C\n:page-slug: same\n:page-draft:\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(
        diagnostics(&site, &report),
        [
            // Static Files' problems come before Pages', which stay with
            // each Page's other diagnostics.
            "output-collision content/same.html: this would be written to `same.html`, like `a.adoc`, so it isn't written",
            "output-collision content/b.adoc: this would be written to `same.html`, like `a.adoc`, so it isn't written",
        ]
    );
    assert_eq!(written(&site), ["same.html"]);
    assert!(
        fs::read_to_string(site.join("output/same.html"))
            .unwrap()
            .contains(">A<")
    );
    // The Page that lost isn't in the Site Model.
    let sources: Vec<&str> = report
        .site
        .pages
        .iter()
        .map(|page| page.source.to_str().unwrap())
        .collect();
    assert_eq!(sources, ["a.adoc", "c.adoc"]);
    assert_eq!(report.site.static_files, []);
}

#[test]
fn a_page_without_a_url_is_an_error() {
    let site = site(
        "no-url",
        &[
            (
                "site.toml",
                "title = \"S\"\npage_url = \"/people/{github}\"\n",
            ),
            ("content/a.adoc", "= A\n:page-github: ann\n"),
            ("content/b.adoc", "= B\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(
        diagnostics(&site, &report),
        [
            "no-url content/b.adoc: this Page has no URL: `page_url` uses `{github}`, but this Page doesn't set `:page-github:`"
        ]
    );
    assert_eq!(written(&site), ["people/ann/index.html"]);
}

#[test]
fn an_unused_static_url_is_reported() {
    let site = site(
        "unused",
        &[
            (
                "site.toml",
                "title = \"S\"\n[static_urls]\n\"extras/\" = \"/\"\n",
            ),
            ("content/index.adoc", "= Home\n"),
        ],
    );
    let report = run(&site);
    assert_eq!(
        diagnostics(&site, &report),
        ["unused-pattern: `static_urls` entry `extras/` matches no Static File"]
    );
}

#[test]
fn bad_url_settings_are_config_errors() {
    for (toml, message) in [
        (
            "page_url = \"{slug}\"\n",
            "`page_url`: `{slug}` must start with `/`",
        ),
        (
            "[static_urls]\n\"extras/\" = \"/robots.txt\"\n",
            "`static_urls`: `extras/` and `/robots.txt` must both end in `/` (a folder) or neither (a file)",
        ),
        (
            "url_style = \"clean\"\n",
            "unknown variant `clean`, expected one of `indexify`, `html`, `drop`",
        ),
    ] {
        let site = site(
            "bad-config",
            &[("site.toml", &format!("title = \"S\"\n{toml}"))],
        );
        let err = config::load(&site, &[]).unwrap_err().to_string();
        assert!(err.contains(message), "{err}");
    }
}
