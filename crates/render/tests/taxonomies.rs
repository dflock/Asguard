//! Issue #21: Tags and Categories.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::{config, diagnostics::Severity};
use asguard_render::build::{Report, build, index};

fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("taxonomies-{name}"));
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

#[test]
fn categories_come_from_folders_and_tags_are_named_by_their_most_common_spelling() {
    let site = site(
        "terms",
        &[
            ("site.toml", BLOG),
            (
                "content/posts/tech/til/a.adoc",
                "= A\n:page-pubdate: 2024-01-01\n:page-tags: Rust; Sigur Rós\n",
            ),
            (
                "content/posts/home & garden/b.adoc",
                "= B\n:page-pubdate: 2024-01-02\n:page-tags: rust, gigs\n",
            ),
            (
                "content/posts/home & garden/c.adoc",
                "= C\n:page-pubdate: 2024-01-03\n:page-tags: rust\n",
            ),
            (
                "content/pages/about.adoc",
                "= About\n:page-tags: gigs\n:page-category: tech\n",
            ),
        ],
    );
    let report = indexed(&site);
    assert_eq!(
        diagnostics(&site, &report),
        [
            "category-outside-collection content/pages/about.adoc: this Page isn't in a Collection, so its Category `tech` is ignored",
            "taxonomy-spelling content/posts/tech/til/a.adoc: the Tag `Rust` is shown as `rust`, its most common spelling",
        ]
    );
    let spelling = &report.diagnostics[1];
    assert_eq!(spelling.place.as_ref().unwrap().line, Some(3));
    let model = &report.site;
    let names = |terms: &asguard_core::taxonomy::Terms| -> Vec<(String, String, usize)> {
        terms
            .iter()
            .map(|(slug, term)| (slug.clone(), term.name.clone(), term.pages.len()))
            .collect()
    };
    let own = |(slug, name, count): (&str, &str, usize)| (slug.to_owned(), name.to_owned(), count);
    assert_eq!(
        names(&model.tags),
        [
            ("gigs", "gigs", 2),
            ("rust", "rust", 3),
            ("sigur-ros", "Sigur Rós", 1)
        ]
        .map(own)
    );
    assert_eq!(
        names(&model.categories),
        [("home-garden", "home & garden", 2), ("tech", "tech", 1)].map(own)
    );
    let a = model.page(Path::new("posts/tech/til/a.adoc")).unwrap();
    assert_eq!(a.meta.tags, ["rust", "Sigur Rós"]);
    assert_eq!(a.meta.category.as_deref(), Some("tech"));
}

#[test]
fn templates_see_the_display_names() {
    let site = site(
        "templates",
        &[
            ("site.toml", BLOG),
            (
                "content/posts/tech/a.adoc",
                "= A\n:page-pubdate: 2024-01-01\n:page-tags: Rust\n",
            ),
            (
                "content/posts/tech/b.adoc",
                "= B\n:page-pubdate: 2024-01-02\n:page-tags: rust\n",
            ),
            (
                "content/posts/tech/c.adoc",
                "= C\n:page-pubdate: 2024-01-03\n:page-tags: rust\n",
            ),
            (
                "templates/page.html",
                "{{ page.category }}|{{ page.category_slug }}|{{ page.tags|join(\",\") }}|{{ page.tag_slugs|join(\",\") }}",
            ),
        ],
    );
    let report = build(&config::load(&site, &[]).unwrap(), &site);
    assert_eq!(report.diagnostics.len(), 1, "{:#?}", report.diagnostics);
    let a = fs::read_to_string(site.join("output/blog/2024/01/01/a/index.html")).unwrap();
    assert_eq!(a, "tech|tech|rust|rust");
}

#[test]
fn strict_makes_a_second_spelling_an_error() {
    let site = site(
        "strict",
        &[
            // `strict` is a top-level key, so it goes before the tables.
            (
                "site.toml",
                &BLOG.replacen("url_style", "strict = true\nurl_style", 1),
            ),
            (
                "content/posts/a.adoc",
                "= A\n:page-pubdate: 2024-01-01\n:page-tags: Rust\n",
            ),
            (
                "content/posts/b.adoc",
                "= B\n:page-pubdate: 2024-01-02\n:page-tags: rust\n",
            ),
            (
                "content/posts/c.adoc",
                "= C\n:page-pubdate: 2024-01-03\n:page-tags: rust\n",
            ),
        ],
    );
    let report = indexed(&site);
    let found: Vec<(&str, Severity)> = report
        .diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.severity))
        .collect();
    assert_eq!(found, [("taxonomy-spelling", Severity::Error)]);
}
