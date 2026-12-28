//! Issue #8: the attribute cascade, from `site.toml` to CLI `-a`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use acdc_parser::{IncludeLoader, ParseResult, parse};
use asguard_core::{
    cascade::{Cascade, PageAttributes},
    config::{self, SiteConfig},
    parse::parser_options,
};

const SITE_TOML: &str = r#"title = "Cascade"

[attributes]
from-site = "site"
root-wins = "site"
posts-wins = "site"
header-wins = "site"
after-blank = "site"
unset-me = "site"
soft-wins = "site"
header-beats-soft = "site"

[profiles.test.attributes]
profile-wins = "profile"
cli-wins = "profile"
"#;

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A Site Directory with `_attributes.adoc` in the Content Folder and in
/// `posts/`, and a Page in each.
fn site(name: &str) -> (PathBuf, SiteConfig) {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cascade")
        .join(name);
    let _ = fs::remove_dir_all(&site);
    write(&site.join("site.toml"), SITE_TOML);
    write(
        &site.join("content/_attributes.adoc"),
        "\
:root-wins: root
:posts-wins: root
:header-wins: root
:soft-wins: root
:built-from-site: {from-site} and root
:page-url: /nope/

// A blank line ends the header; the entries after it still count.
:after-blank: root

include::../partials/urls.adoc[]
:raw: pass:[<b>raw</b>]
:amp: A & <B>
",
    );
    write(
        &site.join("partials/urls.adoc"),
        ":url-acdc: https://github.com/nlopes/acdc\n",
    );
    write(
        &site.join("content/posts/_attributes.adoc"),
        ":posts-wins: posts\n:header-wins: posts\n:unset-me!:\n",
    );
    write(&site.join("content/index.adoc"), "= Home\n\nHome.\n");
    write(
        &site.join("content/posts/2024/post.adoc"),
        "= Post\n:header-wins: header\n:header-beats-soft: header\n:profile-wins: header\n\nPost.\n",
    );
    let mut config = config::load(&site, &["test".to_owned()]).unwrap();
    config
        .lock_cli_attributes(&["cli-wins=cli", "soft-wins=cli@", "header-beats-soft=cli@"])
        .unwrap();
    (site, config)
}

fn parse_page(config: &SiteConfig, attributes: &PageAttributes, page: &Path) -> ParseResult {
    let options = attributes
        .apply(parser_options(config))
        .with_include_loader(IncludeLoader::Disabled)
        .build()
        .unwrap();
    parse(&fs::read_to_string(page).unwrap(), &options).unwrap()
}

fn value(parsed: &ParseResult, name: &str) -> Option<String> {
    let value = parsed.document().attributes().get(name)?;
    Some(value.text().unwrap_or_default().to_owned())
}

#[test]
fn each_layer_overrides_the_one_before() {
    let (site, config) = site("layers");
    let cascade = Cascade::new(&config, &site).unwrap();
    let page = site.join("content/posts/2024/post.adoc");
    let attributes = cascade.page(&page);
    let parsed = parse_page(&config, &attributes, &page);

    for (name, expected) in [
        ("from-site", Some("site")),
        ("root-wins", Some("root")),
        ("after-blank", Some("root")),
        ("built-from-site", Some("site and root")),
        ("posts-wins", Some("posts")),
        ("unset-me", None),
        ("soft-wins", Some("cli")),
        ("header-wins", Some("header")),
        ("header-beats-soft", Some("header")),
        ("profile-wins", Some("profile")),
        ("cli-wins", Some("cli")),
        ("page-relative-src-path", Some("posts/2024/post.adoc")),
        ("page-url", None),
        ("url-acdc", Some("https://github.com/nlopes/acdc")),
        ("raw", Some("<b>raw</b>")),
        ("amp", Some("A & <B>")),
    ] {
        assert_eq!(value(&parsed, name).as_deref(), expected, "{name}");
    }
}

#[test]
fn a_page_sees_only_the_folders_above_it() {
    let (site, config) = site("folders");
    let cascade = Cascade::new(&config, &site).unwrap();
    let page = site.join("content/index.adoc");
    let parsed = parse_page(&config, &cascade.page(&page), &page);
    assert_eq!(value(&parsed, "posts-wins").as_deref(), Some("root"));
    assert_eq!(value(&parsed, "unset-me").as_deref(), Some("site"));
    assert_eq!(
        value(&parsed, "page-relative-src-path").as_deref(),
        Some("index.adoc")
    );
}

#[test]
fn folder_problems_are_reported_once() {
    let (site, config) = site("problems");
    write(
        &site.join("content/notes/_attributes.adoc"),
        ":ok: yes\n\nA stray paragraph.\n",
    );
    let cascade = Cascade::new(&config, &site).unwrap();
    for _ in 0..2 {
        let _ = cascade.page(&site.join("content/notes/a.adoc"));
        let _ = cascade.page(&site.join("content/notes/b.adoc"));
    }
    let diagnostics = cascade.take_diagnostics();
    let found: Vec<(&str, PathBuf, Option<u32>)> = diagnostics
        .iter()
        .map(|d| {
            let place = d.place.as_ref().unwrap();
            let file = place.file.strip_prefix(&site).unwrap().to_path_buf();
            (d.code.as_str(), file, place.line)
        })
        .collect();
    assert_eq!(
        found,
        [
            (
                "folder-attribute-markup",
                PathBuf::from("content/_attributes.adoc"),
                Some(13)
            ),
            (
                "reserved-attribute",
                PathBuf::from("content/_attributes.adoc"),
                Some(6)
            ),
            (
                "folder-attributes-content",
                PathBuf::from("content/notes/_attributes.adoc"),
                Some(3)
            ),
        ],
        "{diagnostics:#?}"
    );
    assert!(cascade.take_diagnostics().is_empty());
}

#[test]
fn cli_attributes() {
    let mut config = config::parse("title = \"S\"\n", Path::new("site.toml"), &[]).unwrap();
    config
        .lock_cli_attributes(&["a=1", "b", "c!", "!d", "a=2", "e=soft@", "f@", "e=locked"])
        .unwrap();
    let locked: Vec<String> = config
        .locked_attributes
        .iter()
        .map(|(name, value)| format!("{name}={value:?}"))
        .collect();
    assert_eq!(
        locked,
        [
            "a=Set(\"2\")",
            "b=Set(\"\")",
            "c=Unset",
            "d=Unset",
            "e=Set(\"locked\")"
        ]
    );
    let soft: Vec<String> = config
        .soft_attributes
        .iter()
        .map(|(name, value)| format!("{name}={value:?}"))
        .collect();
    assert_eq!(soft, ["f=Set(\"\")"]);
    for (spec, problem) in [
        ("env=x", "set by Asguard"),
        ("=x", "no name"),
        ("@", "no name"),
    ] {
        let err = config.lock_cli_attributes(&[spec]).unwrap_err();
        assert!(err.contains(problem), "{spec}: {err}");
    }
}
