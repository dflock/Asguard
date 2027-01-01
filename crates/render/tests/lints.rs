//! Issue #16: undefined attributes, unknown inline macros and strict mode.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::{config, diagnostics::Severity};
use asguard_render::build::{Report, check};

fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lints-{name}"));
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(site.join("content")).unwrap();
    for (path, text) in files {
        let path = site.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    site
}

fn run(site: &Path, profiles: &[&str]) -> Report {
    let profiles: Vec<String> = profiles.iter().map(|name| (*name).to_owned()).collect();
    check(&config::load(site, &profiles).unwrap(), site)
}

/// `severity code line:column: message` for each diagnostic.
fn diagnostics(report: &Report) -> Vec<String> {
    report
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let place = diagnostic.place.as_ref().map_or_else(String::new, |place| {
                format!(" {}:{}", place.line.unwrap_or(0), place.column.unwrap_or(0))
            });
            let severity = match diagnostic.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "info",
            };
            format!(
                "{severity} {}{place}: {}",
                diagnostic.code, diagnostic.message
            )
        })
        .collect()
}

#[test]
fn an_attribute_used_before_it_is_defined_is_reported_but_not_an_escaped_one() {
    let site = site(
        "attributes",
        &[
            ("site.toml", "title = \"S\"\n"),
            (
                "content/page.adoc",
                "= Page\n\nOpen an editor {fn-subl}, or \\{fn-subl}.\n\n:fn-subl: Sublime\n\nNow {fn-subl}.\n",
            ),
        ],
    );
    assert_eq!(
        diagnostics(&run(&site, &[])),
        ["warning missing-attribute 3:16: skipping reference to missing attribute: fn-subl"]
    );
}

#[test]
fn unknown_inline_macros_are_reported_where_they_are() {
    let site = site(
        "macros",
        &[
            ("site.toml", "title = \"S\"\n"),
            (
                "content/page.adoc",
                "= Page\n\n\
                 A list: pagelist:blog[] and a note:[x] here,\n\
                 then on the next line tag::rust[].\n\n\
                 Known ones aren't: wordfootnote:[A note.] kbd:[Ctrl] image:https://example.com/a.png[] xref:page.adoc[].\n\n\
                 Nor in code: `pagelist:blog[]`, +pagelist:blog[]+, or words: like this.\n\n\
                 ----\nverbatim:block[]\n----\n\n\
                 .A caption that wraps\nonto a second line\nimage::a.png[]\n",
            ),
        ],
    );
    let report = run(&site, &[]);
    assert_eq!(
        diagnostics(&report),
        [
            "warning unknown-inline-macro 3:9: `pagelist:blog[…]` looks like an inline macro, but acdc has no `pagelist` macro, so it's shown as text",
            "warning unknown-inline-macro 3:31: `note:[…]` looks like an inline macro, but acdc has no `note` macro, so it's shown as text",
            "warning unknown-inline-macro 4:23: `tag::rust[…]` looks like an inline macro, but acdc has no `tag` macro, so it's shown as text",
            "warning unknown-inline-macro 16:1: `image::a.png[…]` is a block macro inside a paragraph, so it's shown as text",
        ]
    );
    assert_eq!(
        report.diagnostics[0].advice.as_deref(),
        Some("check the name for a typo, or write `+pagelist:blog[…]+` to show it as text")
    );
}

const STRICT_PAGE: &str = "= Page\n\n{nope} and pagelist:blog[].\n\n== Section\n\n==== Skipped a level\n\n----\nnever closed\n";

#[test]
fn strict_makes_recovered_content_undefined_attributes_and_unknown_macros_errors() {
    let site = site(
        "strict",
        &[
            (
                "site.toml",
                "title = \"S\"\n\n[profiles.publish]\nstrict = true\n",
            ),
            ("content/page.adoc", STRICT_PAGE),
        ],
    );
    let severities = |report: &Report| {
        let mut found: Vec<(String, Severity)> = report
            .diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.code.clone(), diagnostic.severity))
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    };
    let owned = |list: &[(&str, Severity)]| -> Vec<(String, Severity)> {
        list.iter()
            .map(|(code, severity)| ((*code).to_owned(), *severity))
            .collect()
    };
    assert_eq!(
        severities(&run(&site, &[])),
        owned(&[
            ("missing-attribute", Severity::Warning),
            ("section-level-out-of-sequence", Severity::Warning),
            ("unknown-inline-macro", Severity::Warning),
            ("unterminated-delimited-block", Severity::Warning),
        ])
    );
    // A section out of sequence isn't recovered content, so it stays a
    // warning.
    assert_eq!(
        severities(&run(&site, &["publish"])),
        owned(&[
            ("missing-attribute", Severity::Error),
            ("section-level-out-of-sequence", Severity::Warning),
            ("unknown-inline-macro", Severity::Error),
            ("unterminated-delimited-block", Severity::Error),
        ])
    );
}
