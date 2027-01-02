//! `asguard index` and `asguard index --json` (#17).

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

/// A small site in its own folder under the test target directory.
fn site(name: &str, pages: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(site.join("content")).unwrap();
    fs::write(
        site.join("site.toml"),
        "title = \"S\"\nurl = \"https://example.test/\"\ntimezone = \"America/Vancouver\"\n\n\
         [profiles.draft]\npublish_drafts = true\n",
    )
    .unwrap();
    for (path, text) in pages {
        let path = site.join("content").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    site
}

fn run(site: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_asguard"))
        .arg("--site")
        .arg(site)
        .args(args)
        .output()
        .expect("run asguard")
}

fn pages() -> [(&'static str, &'static str); 3] {
    [
        (
            "posts/first.adoc",
            "= First Post: A Subtitle\nAda Lovelace <ada@example.test>\n\
             :description: The first one.\n:keywords: rust, web\n\
             :page-pubdate: 2020-04-28 09:30\n:page-series: intro\n\nHello.\n",
        ),
        (
            "posts/later.adoc",
            "= Later\n:page-draft:\n:page-draftdate: 2021-06-16\n:page-tags: Node.js, tools\n\nSoon.\n",
        ),
        ("pages/404.adoc", "= Not Found\n:page-unlisted:\n\nGone.\n"),
    ]
}

/// `index --json` for [`pages`], with `VERSION` for the version.
const EXPECTED: &str = r#"{
  "schema": 1,
  "generator": "asguard VERSION",
  "site": {
    "url": "https://example.test/",
    "title": "S"
  },
  "pages": [
    {
      "source": "pages/404.adoc",
      "url": "/pages/404/",
      "title": "Not Found",
      "slug": "404",
      "description": null,
      "authors": [],
      "pubdate": null,
      "draftdate": null,
      "revdate": null,
      "draft": false,
      "unlisted": true,
      "published": true,
      "tags": [],
      "tag_slugs": [],
      "category": null,
      "category_slug": null,
      "keywords": [],
      "attributes": {
        "relative-src-path": "pages/404.adoc",
        "unlisted": ""
      },
      "collection": null,
      "word_count": 3,
      "reading_minutes": 1
    },
    {
      "source": "posts/first.adoc",
      "url": "/posts/first/",
      "title": "First Post: A Subtitle",
      "slug": "first",
      "description": "The first one.",
      "authors": [
        "Ada Lovelace"
      ],
      "pubdate": "2020-04-28T09:30:00-07:00",
      "draftdate": null,
      "revdate": null,
      "draft": false,
      "unlisted": false,
      "published": true,
      "tags": [
        "rust",
        "web"
      ],
      "tag_slugs": [
        "rust",
        "web"
      ],
      "category": null,
      "category_slug": null,
      "keywords": [
        "rust",
        "web"
      ],
      "attributes": {
        "pubdate": "2020-04-28 09:30",
        "relative-src-path": "posts/first.adoc",
        "series": "intro"
      },
      "collection": null,
      "word_count": 5,
      "reading_minutes": 1
    },
    {
      "source": "posts/later.adoc",
      "url": "/posts/later/",
      "title": "Later",
      "slug": "later",
      "description": null,
      "authors": [],
      "pubdate": null,
      "draftdate": "2021-06-16T00:00:00-07:00",
      "revdate": null,
      "draft": true,
      "unlisted": false,
      "published": false,
      "tags": [
        "Node.js",
        "tools"
      ],
      "tag_slugs": [
        "node-js",
        "tools"
      ],
      "category": null,
      "category_slug": null,
      "keywords": [],
      "attributes": {
        "draft": "",
        "draftdate": "2021-06-16",
        "relative-src-path": "posts/later.adoc",
        "tags": "Node.js, tools"
      },
      "collection": null,
      "word_count": 2,
      "reading_minutes": 1
    }
  ]
}
"#;

#[test]
fn json_is_the_documented_schema() {
    let site = site("cli-index-json", &pages());
    let output = run(&site, &["index", "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = String::from_utf8(output.stdout).unwrap();
    let expected = EXPECTED.replace("VERSION", env!("CARGO_PKG_VERSION"));
    assert_eq!(json, expected);
    assert!(!json.contains("ada@example.test"));
    assert!(!site.join("output").exists());
}

#[test]
fn the_draft_profile_publishes_drafts() {
    let site = site("cli-index-profile", &pages());
    let output = run(&site, &["index", "--json", "--profile", "draft"]);
    let json = String::from_utf8(output.stdout).unwrap();
    assert_eq!(json.matches("\"published\": true").count(), 3, "{json}");
}

#[test]
fn the_listing_has_one_line_per_page() {
    let site = site("cli-index-listing", &pages());
    let output = run(&site, &["index"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "pages/404.adoc\t/pages/404/\t-\tunlisted\tNot Found\n\
         posts/first.adoc\t/posts/first/\t2020-04-28\t-\tFirst Post: A Subtitle\n\
         posts/later.adoc\t/posts/later/\t2021-06-16\tdraft\tLater\n"
    );
}

#[test]
fn json_is_written_even_when_indexing_fails() {
    let site = site(
        "cli-index-error",
        &[("index.adoc", "= Home\n\ninclude::missing.adoc[]\n")],
    );
    let output = run(&site, &["index", "--json"]);
    assert!(!output.status.success());
    let json = String::from_utf8(output.stdout).unwrap();
    assert!(json.contains("\"source\": \"index.adoc\""), "{json}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("include-not-found"), "{stderr}");

    let output = run(&site, &["index", "--json", "--failure-level", "none"]);
    assert!(output.status.success());
}
