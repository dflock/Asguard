//! Issue #3: the parser and converter configuration, end to end.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use acdc_parser::{IncludeLoader, ParseResult, parse, parse_file};
use asguard_core::{
    cascade::PageAttributes,
    config::{self, SiteConfig},
};
use asguard_render::Processor;

const SITE: &str = r#"
title = "Example Site"
url = "https://example.com"

[attributes]
tagline = "from the site"

[profiles.print]
attributes.edition = "print"
"#;

fn site(profiles: &[&str]) -> SiteConfig {
    let profiles: Vec<String> = profiles.iter().map(|&name| name.to_owned()).collect();
    config::parse(SITE, Path::new("site.toml"), &profiles).expect("site.toml")
}

fn processor(profiles: &[&str]) -> Processor {
    Processor::new(&site(profiles)).expect("processor")
}

fn parse_page(processor: &Processor, source: &str) -> ParseResult {
    let options = processor
        .page_options(&PageAttributes::default(), IncludeLoader::Disabled)
        .expect("options");
    parse(source, &options).expect("parse")
}

/// Render and return the HTML, failing on any parse or render warning.
fn render_clean(processor: &Processor, source: &str) -> String {
    let parsed = parse_page(processor, source);
    let rendered = processor.render(&parsed).expect("render");
    assert!(parsed.warnings().is_empty(), "{:?}", parsed.warnings());
    assert!(rendered.warnings.is_empty(), "{:?}", rendered.warnings);
    rendered.html
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn output_has_no_build_machine_paths() {
    let dir = scratch_dir("no-paths");
    let page = dir.join("page.adoc");
    fs::write(
        &page,
        "= Page\n\ndocdir=[{docdir}] docfile=[{docfile}] user-home=[{user-home}]\n",
    )
    .unwrap();
    let processor = processor(&[]);
    let options = processor
        .page_options(&PageAttributes::default(), IncludeLoader::Disabled)
        .unwrap();
    let parsed = parse_file(&page, &options).expect("parse");
    let html = processor.render(&parsed).unwrap().html;

    assert!(
        html.contains("docdir=[] docfile=[page.adoc] user-home=[.]"),
        "{html}"
    );
    assert!(!html.contains(dir.to_str().unwrap()), "{html}");
    if let Ok(home) = std::env::var("HOME") {
        assert!(!html.contains(&home), "{html}");
    }
}

#[test]
fn a_source_block_builds_without_warnings() {
    let html = render_clean(
        &processor(&[]),
        "= Page\n\n[source,rust]\n----\nfn main() {}\n----\n",
    );
    assert!(html.contains("fn"), "{html}");
}

/// Shows that `render_clean` would see a highlighter warning: acdc warns for
/// a highlighter name other than giallo.
#[cfg(feature = "highlighting")]
#[test]
fn another_highlighter_name_warns() {
    let processor = processor(&[]);
    let parsed = parse_page(
        &processor,
        "= Page\n:source-highlighter: rouge\n\n[source,rust]\n----\nfn main() {}\n----\n",
    );
    let rendered = processor.render(&parsed).unwrap();
    assert!(
        !parsed.warnings().is_empty() || !rendered.warnings.is_empty(),
        "expected a warning for `rouge`"
    );
}

#[test]
fn documents_cannot_override_locked_attributes() {
    let source = "\
= Page
:env: local
:env-site!:
:site-gen: other
:site-gen-asguard!:
:site-title: Fake
:site-url: http://fake.example/
:experimental!:
:data-uri:
:docinfodir: /etc
:edition: ebook
:tagline: from the page

env=[{env}] gen=[{site-gen}] title=[{site-title}] url=[{site-url}] docinfodir=[{docinfodir}] edition=[{edition}] tagline=[{tagline}]

ifdef::env-site[env-site is set.]
ifdef::site-gen-asguard[site-gen-asguard is set.]
ifdef::experimental[experimental is set.]
ifndef::data-uri[data-uri is unset.]
";
    let processor = processor(&["print"]);
    let parsed = parse_page(&processor, source);
    let html = processor.render(&parsed).unwrap().html;
    for expected in [
        "env=[site]",
        "gen=[asguard]",
        "title=[Example Site]",
        "url=[<a href=\"https://example.com/\"",
        "docinfodir=[docinfo]",
        // A Profile attribute is locked too.
        "edition=[print]",
        // A site attribute is only a default.
        "tagline=[from the page]",
        "env-site is set.",
        "site-gen-asguard is set.",
        "experimental is set.",
        "data-uri is unset.",
    ] {
        assert!(html.contains(expected), "missing {expected:?} in {html}");
    }
}

#[test]
fn draft_profile_sets_draft() {
    let source = "= Page\n\nifdef::draft[Draft build.]\nifndef::draft[Published build.]\n";
    assert!(render_clean(&processor(&["draft"]), source).contains("Draft build."));
    assert!(render_clean(&processor(&[]), source).contains("Published build."));
}

#[test]
fn missing_attributes_warn() {
    let processor = processor(&[]);
    let parsed = parse_page(&processor, "= Page\n\n{no-such-attribute}\n");
    assert!(
        parsed
            .warnings()
            .iter()
            .any(|warning| format!("{warning:?}").contains("no-such-attribute")),
        "{:?}",
        parsed.warnings()
    );
}

#[test]
fn unknown_block_macros_warn() {
    let processor = processor(&[]);
    let parsed = parse_page(&processor, "= Page\n\npagelsit::posts[]\n");
    assert!(
        parsed
            .warnings()
            .iter()
            .any(|warning| format!("{warning:?}").contains("pagelsit")),
        "{:?}",
        parsed.warnings()
    );
}

const EPOCH_PAGE: &str = "= Page\n\nDates: {docdate} {doctime} {localdate} {localtime} {docyear}\n";
const EPOCH_CHILD: &str = "ASGUARD_TEST_EPOCH_CHILD";

/// Run in a child process by `source_date_epoch_fixes_timestamps`, because
/// acdc reads `SOURCE_DATE_EPOCH` once per process.
#[test]
fn epoch_child() {
    if std::env::var_os(EPOCH_CHILD).is_none() {
        return;
    }
    let html = render_clean(&processor(&[]), EPOCH_PAGE);
    println!("<<<{html}>>>");
}

fn render_with_epoch(epoch: &str) -> String {
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["epoch_child", "--exact", "--nocapture", "--test-threads=1"])
        .env(EPOCH_CHILD, "1")
        .env("SOURCE_DATE_EPOCH", epoch)
        .env("TZ", "UTC")
        .output()
        .expect("run child");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{stdout}");
    let start = stdout.find("<<<").expect("child output") + 3;
    let end = stdout.find(">>>").expect("child output");
    stdout[start..end].to_owned()
}

#[test]
fn source_date_epoch_fixes_timestamps() {
    // 2023-11-14T22:13:20Z
    let first = render_with_epoch("1700000000");
    let second = render_with_epoch("1700000000");
    assert_eq!(first, second);
    assert!(first.contains("2023-11-14"), "{first}");
    assert!(first.contains("22:13:20"), "{first}");
}
