use std::path::Path;

use super::{Attribute, ConfigError, SiteConfig, parse};

/// The author's site, from `pelicanconf.py` and `publishconf.py`.
const SITE: &str = r#"
title = "duncan\u00ADlock\u00AD.net"
url = "http://duncanlock.test"

[feeds]
enabled = false

[sitemap]
enabled = false

[attributes]
author = "Duncan Lock"

[profiles.publish]
url = "https://duncanlock.net"
feeds.enabled = true
sitemap.enabled = true
"#;

fn config(source: &str, profiles: &[&str]) -> Result<SiteConfig, ConfigError> {
    let profiles: Vec<String> = profiles.iter().map(|&name| name.to_owned()).collect();
    parse(source, Path::new("site.toml"), &profiles)
}

fn message(source: &str, profiles: &[&str]) -> String {
    config(source, profiles)
        .expect_err("should fail")
        .to_string()
}

fn set(value: &str) -> Attribute {
    Attribute::Set(value.to_owned())
}

#[test]
fn base_settings_without_profiles() {
    let site = config(SITE, &[]).unwrap();
    assert_eq!(site.title, "duncan\u{AD}lock\u{AD}.net");
    assert_eq!(site.url.unwrap().as_str(), "http://duncanlock.test/");
    assert!(!site.feeds);
    assert!(!site.sitemap);
    assert!(!site.publish_drafts);
    assert_eq!(site.profiles, [] as [String; 0]);
    assert_eq!(site.attributes["author"], set("Duncan Lock"));
    assert!(site.locked_attributes.is_empty());
}

#[test]
fn publish_changes_url_and_turns_on_feeds_and_sitemap() {
    let site = config(SITE, &["publish"]).unwrap();
    assert_eq!(site.url.unwrap().as_str(), "https://duncanlock.net/");
    assert!(site.feeds);
    assert!(site.sitemap);
    assert_eq!(site.profiles, ["publish"]);
}

const TWO_PROFILES: &str = r#"
title = "Site"
[profiles.a]
title = "A"
attributes.edition = "a"
[profiles.b]
title = "B"
attributes.edition = "b"
"#;

#[test]
fn later_profiles_win() {
    let ab = config(TWO_PROFILES, &["a", "b"]).unwrap();
    assert_eq!(ab.title, "B");
    assert_eq!(ab.locked_attributes["edition"], set("b"));
    let ba = config(TWO_PROFILES, &["b", "a"]).unwrap();
    assert_eq!(ba.title, "A");
    assert_eq!(ba.locked_attributes["edition"], set("a"));
}

#[test]
fn a_repeated_profile_applies_again() {
    let aba = config(TWO_PROFILES, &["a", "b", "a"]).unwrap();
    assert_eq!(aba.title, "A");
    assert_eq!(aba.profiles, ["a", "b", "a"]);
}

#[test]
fn draft_is_built_in() {
    let site = config(SITE, &["publish", "draft"]).unwrap();
    assert!(site.publish_drafts);
    assert_eq!(site.locked_attributes["draft"], set(""));
    assert!(site.feeds);
}

#[test]
fn a_draft_table_adds_to_the_built_in_profile() {
    let source = "title = \"Site\"\n[profiles.draft]\nattributes.watermark = \"DRAFT\"\n";
    let site = config(source, &["draft"]).unwrap();
    assert!(site.publish_drafts);
    assert_eq!(site.locked_attributes["draft"], set(""));
    assert_eq!(site.locked_attributes["watermark"], set("DRAFT"));
}

#[test]
fn profile_attributes_are_locked_and_base_attributes_are_not() {
    let source = r#"
title = "Site"
[attributes]
icons = "font"
[profiles.print]
attributes = { icons = false, toc = true, level = 2 }
"#;
    let site = config(source, &["print"]).unwrap();
    assert_eq!(site.attributes["icons"], set("font"));
    assert_eq!(site.locked_attributes["icons"], Attribute::Unset);
    assert_eq!(site.locked_attributes["toc"], set(""));
    assert_eq!(site.locked_attributes["level"], set("2"));
}

#[test]
fn unknown_profile_lists_the_defined_ones() {
    assert_eq!(
        message(SITE, &["publsh"]),
        "unknown Profile `publsh`; the site defines `draft`, `publish`"
    );
}

#[test]
fn unknown_key_is_located() {
    let source = "title = \"Site\"\ntitel = \"x\"\n";
    let err = message(source, &[]);
    assert!(
        err.starts_with("site.toml:2:1: unknown field `titel`"),
        "{err}"
    );
}

#[test]
fn unknown_key_in_a_profile_is_located() {
    let source = "title = \"Site\"\n\n[profiles.publish]\nfeeds.enable = true\n";
    let err = message(source, &[]);
    assert!(
        err.starts_with("site.toml:4:7: unknown field `enable`"),
        "{err}"
    );
}

#[test]
fn profiles_cannot_nest() {
    let source = "title = \"Site\"\n[profiles.a.profiles.b]\ntitle = \"B\"\n";
    let err = message(source, &[]);
    assert!(
        err.starts_with("site.toml:2:")
            && err.contains("`profiles` can't be set inside the Profile `a`"),
        "{err}"
    );
}

#[test]
fn profile_names_are_checked() {
    let err = message("title = \"Site\"\n[profiles.Publish]\n", &[]);
    assert!(
        err.starts_with("site.toml:2:11: Profile name `Publish`"),
        "{err}"
    );
}

#[test]
fn title_is_required() {
    assert_eq!(message("", &[]), "site.toml: `title` is required");
}

#[test]
fn url_is_checked_and_gets_a_trailing_slash() {
    let site = config("title = \"S\"\nurl = \"https://example.com/docs\"\n", &[]).unwrap();
    assert_eq!(site.url.unwrap().as_str(), "https://example.com/docs/");
    let err = message("title = \"S\"\nurl = \"ftp://example.com/\"\n", &[]);
    assert!(
        err.starts_with("site.toml:2:7: `url` must start with"),
        "{err}"
    );
    let err = message("title = \"S\"\nurl = \"example.com\"\n", &[]);
    assert!(
        err.starts_with("site.toml:2:7: `url` isn't a valid URL"),
        "{err}"
    );
}

#[test]
fn feeds_and_sitemap_follow_url_unless_set() {
    let with_url = config("title = \"S\"\nurl = \"https://example.com\"\n", &[]).unwrap();
    assert!(with_url.feeds && with_url.sitemap);
    let without = config("title = \"S\"\n", &[]).unwrap();
    assert!(!without.feeds && !without.sitemap);
}

#[test]
fn feeds_without_url_is_an_error() {
    let err = message("title = \"S\"\n[feeds]\nenabled = true\n", &[]);
    assert_eq!(
        err,
        "site.toml:3:11: `feeds.enabled = true` needs an absolute site `url`"
    );
}

#[test]
fn invalid_toml_is_located() {
    let err = message("title = \n", &[]);
    assert!(err.starts_with("site.toml:1:"), "{err}");
}

#[test]
fn reserved_attributes_are_errors() {
    let err = message("title = \"S\"\n[attributes]\nSite-Title = \"x\"\n", &[]);
    assert_eq!(
        err,
        "site.toml:3:1: attribute `Site-Title` is set by Asguard and can't be set in `site.toml`"
    );
    let err = message(
        "title = \"S\"\n[profiles.p]\nattributes.allow-uri-read = true\n",
        &[],
    );
    assert!(
        err.starts_with("site.toml:3:12: attribute `allow-uri-read`"),
        "{err}"
    );
}

#[test]
fn include_budget() {
    assert_eq!(
        config("title = \"S\"\n", &[])
            .unwrap()
            .max_total_include_bytes,
        64 * 1024 * 1024
    );
    let site = config("title = \"S\"\n[includes]\nmax_total_bytes = 1000\n", &[]).unwrap();
    assert_eq!(site.max_total_include_bytes, 1000);
    let err = message("title = \"S\"\n[includes]\nmax_total_bytes = -1\n", &[]);
    assert!(err.starts_with("site.toml:3:19:"), "{err}");
}

#[test]
fn content_defaults_to_content() {
    assert_eq!(
        config("title = \"S\"\n", &[]).unwrap().content,
        Path::new("content")
    );
    let site = config("title = \"S\"\ncontent = \"docs/modules\"\n", &[]).unwrap();
    assert_eq!(site.content, Path::new("docs/modules"));
}

#[test]
fn content_must_be_inside_the_site_directory() {
    for value in ["../elsewhere", "/srv/content", "docs/../../x", ""] {
        let err = message(&format!("title = \"S\"\ncontent = \"{value}\"\n"), &[]);
        assert!(
            err.starts_with("site.toml:2:11: `content` must be a folder inside the site directory"),
            "{value}: {err}"
        );
    }
}

#[test]
fn load_checks_the_content_folder_exists() {
    let dir = std::env::temp_dir().join(format!("asguard-config-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("site.toml"), "title = \"S\"\n").unwrap();

    let err = super::load(&dir, &[])
        .expect_err("no content folder")
        .to_string();
    assert!(err.ends_with("the content folder `content` doesn't exist. Create it, or set `content` to another folder"), "{err}");

    std::fs::write(dir.join("site.toml"), "title = \"S\"\ncontent = \"docs\"\n").unwrap();
    let err = super::load(&dir, &[])
        .expect_err("no docs folder")
        .to_string();
    assert!(
        err.ends_with("site.toml:2:11: the content folder `docs` doesn't exist"),
        "{err}"
    );

    std::fs::create_dir(dir.join("docs")).unwrap();
    assert_eq!(super::load(&dir, &[]).unwrap().content, Path::new("docs"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn output_defaults_to_output_and_cant_overlap_content() {
    assert_eq!(
        config("title = \"S\"\n", &[]).unwrap().output,
        Path::new("output")
    );
    let site = config("title = \"S\"\noutput = \"./build/site\"\n", &[]).unwrap();
    assert_eq!(site.output, Path::new("build/site"));
    for (value, expected) in [
        (
            "content/out",
            "site.toml:2:10: the output folder `content/out` can't overlap the content folder `content`",
        ),
        (
            ".",
            "site.toml:2:10: `output` can't be the site directory itself",
        ),
        (
            "../out",
            "site.toml:2:10: `output` must be a folder inside the site directory",
        ),
    ] {
        let err = message(&format!("title = \"S\"\noutput = \"{value}\"\n"), &[]);
        assert!(err.starts_with(expected), "{err}");
    }
    let err = message(
        "title = \"S\"\ncontent = \"site\"\noutput = \"site/..\"\n",
        &[],
    );
    assert!(err.contains("must be a folder inside"), "{err}");
    let err = message("title = \"S\"\ncontent = \".\"\n", &[]);
    assert!(
        err.contains("the output folder `output` can't overlap the content folder `.`"),
        "{err}"
    );
}

#[test]
fn theme_is_a_folder_inside_the_site_directory() {
    assert_eq!(config("title = \"S\"\n", &[]).unwrap().theme, None);
    let site = config("title = \"S\"\ntheme = \"themes/blueprint\"\n", &[]).unwrap();
    assert_eq!(site.theme.as_deref(), Some(Path::new("themes/blueprint")));
    let err = message("title = \"S\"\ntheme = \"/srv/theme\"\n", &[]);
    assert!(
        err.starts_with("site.toml:2:9: `theme` must be a folder inside the site directory"),
        "{err}"
    );
}

#[test]
fn extra_is_free_form_and_profiles_replace_its_keys() {
    let source = r#"
title = "S"

[extra]
description = "Blog & recipes"
copyright_from = 1998
twitter_card = true
site_links = [{ label = "Home", icon = "home", url = "/" }]

[profiles.publish.extra]
twitter_card = false
analytics = "G-1"
"#;
    let base = config(source, &[]).unwrap();
    assert_eq!(base.extra["description"].as_str(), Some("Blog & recipes"));
    assert_eq!(base.extra["copyright_from"].as_integer(), Some(1998));
    assert_eq!(base.extra["site_links"][0]["icon"].as_str(), Some("home"));
    assert!(!base.extra.contains_key("analytics"));

    let publish = config(source, &["publish"]).unwrap();
    assert_eq!(publish.extra["twitter_card"].as_bool(), Some(false));
    assert_eq!(publish.extra["analytics"].as_str(), Some("G-1"));
    assert_eq!(
        publish.extra["description"].as_str(),
        Some("Blog & recipes")
    );
}

#[test]
fn collections() {
    let site = config(
        r#"
title = "S"

[collections.blog]
folder = "posts/"
permalink = "/blog/{year}/{month}/{day}/{slug}/"

[collections.notes]
folder = "notes"
permalink = "/{collection}/{slug}"
sort = "revdate"
"#,
        &[],
    )
    .unwrap();
    let blog = &site.collections["blog"];
    assert_eq!(
        (blog.folder.as_str(), blog.sort),
        ("posts", crate::collections::SortKey::Pubdate)
    );
    assert_eq!(
        site.collections["notes"].sort,
        crate::collections::SortKey::Revdate
    );
    let (name, _) = site.collection_of(Path::new("posts/tech/a.adoc")).unwrap();
    assert_eq!(name, "blog");
    assert!(site.collection_of(Path::new("pages/a.adoc")).is_none());
}

#[test]
fn bad_collections_are_refused() {
    let table = |body: &str| format!("title = \"S\"\n[collections.blog]\n{body}\n");
    for (source, expected) in [
        (
            table("folder = \"../posts\"\npermalink = \"/{slug}\""),
            "`collections.blog.folder`: `../posts` must be a folder in the content folder",
        ),
        (
            table("folder = \"\"\npermalink = \"/{slug}\""),
            "`collections.blog.folder`: `` must be a folder",
        ),
        (
            table("folder = \"posts\"\npermalink = \"blog/{slug}\""),
            "`collections.blog.permalink`: `blog/{slug}` must start with `/`",
        ),
        (
            table("folder = \"posts\"\npermalink = \"/{slug}\"\nsort = \"title\""),
            "unknown variant `title`",
        ),
        (
            table("folder = \"posts\"\npermalink = \"/{slug}\"\nfeed = true"),
            "unknown field `feed`",
        ),
        (
            table("folder = \"posts\""),
            "missing field `permalink`",
        ),
        (
            "title = \"S\"\n[collections.Blog]\nfolder = \"posts\"\npermalink = \"/{slug}\"\n"
                .to_owned(),
            "Collection name `Blog` must start with a lowercase letter",
        ),
        (
            table(
                "folder = \"posts\"\npermalink = \"/{slug}\"\n[collections.tech]\nfolder = \"posts/tech\"\npermalink = \"/tech/{slug}\"",
            ),
            "the Collections `blog` (`posts`) and `tech` (`posts/tech`) overlap",
        ),
        (
            "title = \"S\"\n[profiles.p.collections.blog]\nfolder = \"posts\"\npermalink = \"/{slug}\"\n"
                .to_owned(),
            "`collections` can't be set inside the Profile `p`",
        ),
    ] {
        let message = message(&source, &[]);
        assert!(message.contains(expected), "{source}\n{message}");
    }
}
