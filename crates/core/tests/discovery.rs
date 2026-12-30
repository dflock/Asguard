//! Issue #5: discovery of Pages, Partials, Site Files and Static Files.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::{
    config,
    discovery::{Discovery, Kind, discover},
};

fn touch(site: &Path, path: &str) {
    let path = site.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "x\n").unwrap();
}

fn site(name: &str, toml: &str, files: &[&str]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("discovery")
        .join(name);
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(site.join("content")).unwrap();
    fs::write(site.join("site.toml"), format!("title = \"T\"\n{toml}")).unwrap();
    for file in files {
        touch(&site, file);
    }
    site
}

fn run(site: &Path) -> Discovery {
    let config = config::load(site, &[]).unwrap();
    discover(&config, site).unwrap()
}

fn listing(discovery: &Discovery) -> Vec<String> {
    discovery
        .files
        .iter()
        .map(|file| format!("{} {}", file.kind, file.path.display()))
        .collect()
}

#[test]
fn each_kind_of_file() {
    let site = site(
        "kinds",
        "static = [\"images\"]\npartials = [\"includes\"]\n",
        &[
            "content/index.adoc",
            "content/posts/2024/hello.adoc",
            "content/posts/2024/hello.ASCIIDOC",
            "content/posts/_draft-notes.adoc",
            "content/_shared/footer.adoc",
            "content/partials/a.adoc",
            "content/docs/partials/b.adoc",
            "content/includes/posts/c.adoc",
            "content/_attributes.adoc",
            "content/docs/nav.adoc",
            "content/docs/_attributes.adoc",
            "content/pages/cv.html",
            "content/pages/cv-docinfo.html",
            "content/pages/cv-docinfo-footer.html",
            "content/pages/-docinfo.html",
            "content/images/logo.svg",
            "content/images/x-docinfo.html",
            "content/images/page.adoc",
            "content/static/robots.txt",
            "content/docs/static/not-a-static-folder.adoc",
        ],
    );
    let discovery = run(&site);
    assert!(
        discovery.diagnostics.is_empty(),
        "{:#?}",
        discovery.diagnostics
    );
    assert_eq!(
        listing(&discovery),
        [
            "site-file _attributes.adoc",
            "partial _shared/footer.adoc",
            "site-file docs/_attributes.adoc",
            "site-file docs/nav.adoc",
            "partial docs/partials/b.adoc",
            "page docs/static/not-a-static-folder.adoc",
            "static-file images/logo.svg",
            "static-file images/page.adoc",
            "static-file images/x-docinfo.html",
            "partial includes/posts/c.adoc",
            "page index.adoc",
            "static-file pages/-docinfo.html",
            "partial pages/cv-docinfo-footer.html",
            "partial pages/cv-docinfo.html",
            "static-file pages/cv.html",
            "partial partials/a.adoc",
            "page posts/2024/hello.ASCIIDOC",
            "page posts/2024/hello.adoc",
            "partial posts/_draft-notes.adoc",
            "static-file static/robots.txt",
        ]
    );
    assert_eq!(discovery.of_kind(Kind::Page).count(), 4);
}

#[test]
fn ignore_patterns_and_hidden_files() {
    let site = site(
        "ignore",
        "static = [\"extras\"]\nignore = [\"stats\", \"*.py\", \"pages/old/*\", \"build/\", \"never-there\"]\n",
        &[
            "content/stats/stats.adoc",
            "content/posts/stats/kept-no-wait.adoc",
            "content/tools/make.py",
            "content/pages/old/a.adoc",
            "content/pages/old.adoc",
            "content/pages/new.adoc",
            "content/build/x.html",
            "content/notes/build",
            "content/.git/config",
            "content/posts/.hidden.adoc",
            "content/posts/draft.adoc~",
            "content/extras/.htaccess",
        ],
    );
    let discovery = run(&site);
    assert_eq!(
        listing(&discovery),
        [
            "static-file extras/.htaccess",
            "static-file notes/build",
            "page pages/new.adoc",
            "page pages/old.adoc",
        ]
    );
    let ignored: Vec<String> = discovery
        .ignored
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    assert_eq!(
        ignored,
        [
            ".git",
            "build",
            "pages/old/a.adoc",
            "posts/.hidden.adoc",
            "posts/draft.adoc~",
            "posts/stats",
            "stats",
            "tools/make.py",
        ]
    );
    let warnings: Vec<&str> = discovery
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(
        warnings,
        ["`ignore` pattern `never-there` matches nothing in the Content Folder"]
    );
}

#[cfg(unix)]
#[test]
fn symlinks() {
    use std::os::unix::fs::symlink;

    let site = site(
        "symlinks",
        "",
        &["shared/inside.adoc", "content/real/a.adoc"],
    );
    let outside = site.parent().unwrap().join("symlinks-outside.adoc");
    fs::write(&outside, "x\n").unwrap();
    symlink(
        site.join("shared/inside.adoc"),
        site.join("content/inside.adoc"),
    )
    .unwrap();
    symlink(&outside, site.join("content/outside.adoc")).unwrap();
    symlink(site.join("content/real"), site.join("content/linked")).unwrap();

    let discovery = run(&site);
    assert_eq!(
        listing(&discovery),
        ["page inside.adoc", "page real/a.adoc"]
    );
    let problems: Vec<(String, String)> = discovery
        .diagnostics
        .iter()
        .map(|d| {
            let file = d.place.as_ref().unwrap().file.file_name().unwrap();
            (file.to_string_lossy().into_owned(), d.message.clone())
        })
        .collect();
    assert_eq!(
        problems,
        [
            (
                "linked".to_owned(),
                "a symlink to a folder isn't followed".to_owned()
            ),
            (
                "outside.adoc".to_owned(),
                "the symlink points outside the Site Directory, so it's skipped".to_owned()
            ),
        ]
    );
}

#[test]
fn bad_patterns_are_config_errors() {
    for (toml, expected) in [
        (
            "ignore = [\"a[\"]",
            "site.toml:2:11: `ignore`: `a[` isn't a valid pattern",
        ),
        (
            "static = [\"../up\"]",
            "site.toml:2:11: `static`: `../up` can't go above the Content Folder",
        ),
        (
            "partials = [\"/\"]",
            "site.toml:2:13: `partials`: `/` is an empty pattern",
        ),
    ] {
        let source = format!("title = \"T\"\n{toml}\n");
        let err = config::parse(&source, Path::new("site.toml"), &[])
            .unwrap_err()
            .to_string();
        assert!(err.starts_with(expected), "{err}");
    }
}
