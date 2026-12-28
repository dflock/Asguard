//! Issue #6: diagnostics, with include chains, as text and JSON.

use std::{
    fs,
    path::{Path, PathBuf},
};

use acdc_parser::parse_file;
use asguard_core::{
    config,
    diagnostics::{
        Color, Diagnostic, FailureLevel, IncludeTree, LogFormat, Reporter, Severity, diagnostics,
    },
    includes::SiteIncludes,
    parse::parser_options,
};

/// A Site Directory with a warning two includes deep, through a target
/// written with an attribute reference.
fn site(name: &str) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("diagnostics")
        .join(name);
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(site.join("content/partials/deep")).unwrap();
    fs::write(
        site.join("content/page.adoc"),
        "= Page\n:pdir: partials\n\nIntro.\n\ninclude::{pdir}/a.adoc[]\n",
    )
    .unwrap();
    fs::write(
        site.join("content/partials/a.adoc"),
        "A line.\n\ninclude::deep/b.adoc[]\n",
    )
    .unwrap();
    fs::write(
        site.join("content/partials/deep/b.adoc"),
        "B line.\n\nSee {nope}.\n",
    )
    .unwrap();
    site
}

fn page_diagnostics(site: &Path) -> Vec<Diagnostic> {
    let config = config::parse("title = \"S\"\n", Path::new("site.toml"), &[]).unwrap();
    let includes = SiteIncludes::new(site).unwrap();
    let options = parser_options(&config)
        .with_include_loader(includes.loader())
        .build()
        .unwrap();
    let page = site.join("content/page.adoc");
    let parsed = parse_file(&page, &options).unwrap();
    diagnostics(&parsed, &IncludeTree::new(&page, &includes))
}

fn report(site: &Path, format: LogFormat, diagnostics: &[Diagnostic]) -> String {
    let mut reporter = Reporter::new(Vec::new(), format, Color::Never, site);
    for diagnostic in diagnostics {
        reporter.report(diagnostic).unwrap();
    }
    String::from_utf8(reporter.into_inner()).unwrap()
}

#[test]
fn a_warning_in_a_partial_shows_the_include_lines() {
    let site = site("partial");
    let diagnostics = page_diagnostics(&site);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    let warning = &diagnostics[0];
    assert_eq!(warning.code, "missing-attribute");
    assert_eq!(warning.severity, Severity::Warning);

    let text = report(&site, LogFormat::Human, &diagnostics);
    for expected in [
        // The line in the Partial, with its snippet.
        "content/partials/deep/b.adoc:3:5",
        "See {nope}.",
        // Where b.adoc was included, then where a.adoc was.
        "content/partials/a.adoc:3:1: included from here",
        "include::deep/b.adoc[]",
        "content/page.adoc:6:1: included from here",
        "include::{pdir}/a.adoc[]",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
    }
    let inner = text.find("partials/a.adoc:3:1").unwrap();
    let outer = text.find("page.adoc:6:1").unwrap();
    assert!(inner < outer, "innermost include first:\n{text}");
}

#[test]
fn json_output_is_one_stable_object_per_line() {
    let site = site("json");
    let json = report(&site, LogFormat::Json, &page_diagnostics(&site));
    assert_eq!(
        json,
        concat!(
            r#"{"severity":"warning","code":"missing-attribute","#,
            r#""message":"skipping reference to missing attribute: nope","#,
            r#""file":"content/partials/deep/b.adoc","line":3,"column":5,"#,
            r#""advice":null,"#,
            r#""included_from":["#,
            r#"{"file":"content/partials/a.adoc","line":3,"column":1},"#,
            r#"{"file":"content/page.adoc","line":6,"column":1}]}"#,
            "\n"
        )
    );
}

#[test]
fn a_refused_include_is_an_error_at_the_include_line() {
    let site = site("refused");
    fs::write(
        site.join("content/page.adoc"),
        "= Page\n\ninclude::../../outside.adoc[]\n",
    )
    .unwrap();
    let diagnostics = page_diagnostics(&site);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    let refused = &diagnostics[0];
    assert_eq!(refused.code, "include-refused");
    assert_eq!(refused.severity, Severity::Error);
    assert!(
        refused
            .message
            .ends_with("it is outside the site directory"),
        "{}",
        refused.message
    );
    let place = refused.place.as_ref().unwrap();
    assert_eq!((place.line, place.column), (Some(3), Some(1)));
    assert!(place.file.ends_with("content/page.adoc"));
}

#[test]
fn config_errors_show_the_site_toml_line() {
    let site = site("config");
    fs::write(site.join("site.toml"), "title = \"S\"\ntitel = \"x\"\n").unwrap();
    let error = config::load(&site, &[]).unwrap_err();
    let text = report(
        &site,
        LogFormat::Human,
        &[Diagnostic::from_config_error(&error)],
    );
    assert!(
        text.contains("site.toml:2:1: unknown field `titel`"),
        "{text}"
    );
    assert!(text.contains("titel = \"x\""), "snippet:\n{text}");
}

#[test]
fn the_reporter_applies_the_failure_level() {
    let site = site("reporter");
    let mut reporter = Reporter::new(Vec::new(), LogFormat::Json, Color::Never, &site);
    assert!(!reporter.fails(FailureLevel::Warn));
    reporter
        .report(&Diagnostic::new(Severity::Warning, "test", "a warning"))
        .unwrap();
    assert!(reporter.fails(FailureLevel::Warn));
    assert!(!reporter.fails(FailureLevel::Error));
    reporter
        .report(&Diagnostic::new(Severity::Error, "test", "an error"))
        .unwrap();
    assert!(reporter.fails(FailureLevel::Error));
    assert!(!reporter.fails(FailureLevel::None));
    assert_eq!((reporter.errors(), reporter.warnings()), (1, 1));
}

#[test]
fn failure_level_in_site_toml() {
    let config = config::parse(
        "title = \"S\"\nfailure_level = \"warning\"\n",
        Path::new("site.toml"),
        &[],
    )
    .unwrap();
    assert_eq!(config.failure_level, FailureLevel::Warn);
    let default = config::parse("title = \"S\"\n", Path::new("site.toml"), &[]).unwrap();
    assert_eq!(default.failure_level, FailureLevel::Error);
}

/// acdc gives no include chain for warnings from reading includes or from
/// tables, so the chain comes from the include tree.
#[test]
fn warnings_without_an_acdc_chain_still_show_the_include_lines() {
    let site = site("no-chain");
    fs::write(
        site.join("content/partials/deep/b.adoc"),
        "B line.\n\ninclude::gone.adoc[]\n\n|===\n|a|b\n|c\n",
    )
    .unwrap();
    let diagnostics = page_diagnostics(&site);
    let codes: Vec<&str> = diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(
        codes,
        [
            "include-not-found",
            "unterminated-table",
            "table-incomplete-row"
        ]
    );
    for diagnostic in &diagnostics {
        let chain: Vec<(String, Option<u32>)> = diagnostic
            .included_from
            .iter()
            .map(|place| {
                let file = place
                    .file
                    .strip_prefix(&site)
                    .unwrap()
                    .display()
                    .to_string();
                (file, place.line)
            })
            .collect();
        assert_eq!(
            chain,
            [
                ("content/partials/a.adoc".to_owned(), Some(3)),
                ("content/page.adoc".to_owned(), Some(6)),
            ],
            "{}",
            diagnostic.code
        );
    }
}
