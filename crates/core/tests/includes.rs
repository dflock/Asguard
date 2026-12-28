//! Issue #4: the site include provider.

use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};

use acdc_parser::{Options, ParseResult, parse_file};
use asguard_core::{
    config,
    includes::{
        IncludeProblem, Outcome, Refusal, SiteIncludes, include_limit_advice, include_problems,
    },
    parse::parser_options,
};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sandbox/site");

fn options(includes: &SiteIncludes, site_toml: &str) -> Options {
    let site = config::parse(site_toml, Path::new("site.toml"), &[]).expect("site.toml");
    parser_options(&site)
        .with_include_loader(includes.loader())
        .build()
        .expect("options")
}

fn parse_page(
    site_dir: &Path,
    page: &Path,
) -> (SiteIncludes, Result<ParseResult, acdc_parser::Error>) {
    let includes = SiteIncludes::new(site_dir).expect("site dir");
    let result = parse_file(page, &options(&includes, "title = \"S\"\n"));
    (includes, result)
}

/// The outcome of each include, by the requested file's name.
fn outcomes(includes: &SiteIncludes) -> Vec<(String, Outcome)> {
    includes
        .records()
        .into_iter()
        .map(|record| {
            let name = record
                .requested
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            (name, record.outcome)
        })
        .collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("includes")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The cases from `spike/RESULTS.md` §4.
#[test]
fn sandbox_fixture_behaves_as_in_the_spike() {
    let site = Path::new(FIXTURE);
    let (includes, parsed) = parse_page(site, &site.join("main.adoc"));
    let parsed = parsed.expect("parse");

    assert_eq!(
        outcomes(&includes),
        [
            ("ok.adoc".to_owned(), Outcome::Loaded),
            ("attrs.adoc".to_owned(), Outcome::Loaded),
            (
                "outside.adoc".to_owned(),
                Outcome::Refused(Refusal::OutsideSite)
            ),
            (
                "link.adoc".to_owned(),
                Outcome::Refused(Refusal::SymlinkOutsideSite)
            ),
            ("missing.adoc".to_owned(), Outcome::NotFound),
            ("also-missing.adoc".to_owned(), Outcome::NotFound),
        ]
    );

    // The attributes-only include took effect, and nothing outside the site
    // reached the document.
    // `attribute-missing=warn` is on, so `{product}` would warn if attrs.adoc
    // hadn't set it.
    assert!(
        !parsed.warnings().iter().any(|warning| matches!(
            warning.kind,
            acdc_parser::WarningKind::MissingAttribute { .. }
        )),
        "{:?}",
        parsed.warnings()
    );
    assert!(
        !format!("{:?}", parsed.document()).contains("secret"),
        "content from outside the site"
    );

    // The missing optional include gives no problem; the others do.
    let problems = include_problems(&parsed);
    let lines: Vec<u32> = problems.iter().map(|p| p.line_column.unwrap().0).collect();
    assert_eq!(lines, [9, 11, 15], "{problems:#?}");
}

#[test]
fn refusals_name_the_include_line_the_resolved_path_and_the_reason() {
    let site = Path::new(FIXTURE);
    let (_, parsed) = parse_page(site, &site.join("main.adoc"));
    let problems = include_problems(&parsed.unwrap());
    let outside = fs::canonicalize(site.join("../outside.adoc")).unwrap();

    let refused: Vec<&IncludeProblem> = problems.iter().filter(|p| p.refused).collect();
    assert_eq!(refused.len(), 2, "{problems:#?}");
    for (problem, line, reason) in [
        (refused[0], 9, "it is outside the site directory"),
        (
            refused[1],
            11,
            "it is a symlink to a file outside the site directory",
        ),
    ] {
        assert_eq!(
            problem.file.as_deref(),
            Some(site.join("main.adoc").as_path())
        );
        assert_eq!(problem.line_column, Some((line, 1)));
        assert_eq!(
            problem.to_string(),
            format!(
                "{}:{line}:1: include refused {}: {reason}",
                site.join("main.adoc").display(),
                outside.display()
            )
        );
    }

    let missing = problems.iter().find(|p| !p.refused).unwrap();
    assert!(
        missing.message.ends_with("also-missing.adoc doesn't exist"),
        "{missing}"
    );
}

#[test]
fn nested_includes_resolve_from_the_including_file() {
    let site = scratch("nested");
    fs::create_dir_all(site.join("partials/deeper")).unwrap();
    fs::write(
        site.join("page.adoc"),
        "= P\n\ninclude::partials/a.adoc[]\n",
    )
    .unwrap();
    fs::write(
        site.join("partials/a.adoc"),
        "A.\n\ninclude::deeper/b.adoc[]\n",
    )
    .unwrap();
    fs::write(site.join("partials/deeper/b.adoc"), "B.\n").unwrap();

    let (includes, parsed) = parse_page(&site, &site.join("page.adoc"));
    assert!(include_problems(&parsed.unwrap()).is_empty());
    assert_eq!(
        outcomes(&includes),
        [
            ("a.adoc".to_owned(), Outcome::Loaded),
            ("b.adoc".to_owned(), Outcome::Loaded)
        ]
    );
}

#[test]
fn a_refused_optional_include_is_still_reported() {
    let site = scratch("optional");
    fs::write(
        site.join("page.adoc"),
        "= P\n\ninclude::../../outside.adoc[opts=optional]\n",
    )
    .unwrap();

    let (includes, parsed) = parse_page(&site, &site.join("page.adoc"));
    let problems = include_problems(&parsed.unwrap());
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert!(problems[0].refused);
    assert_eq!(
        outcomes(&includes)[0].1,
        Outcome::Refused(Refusal::OutsideSite)
    );
}

#[test]
fn symlinks_inside_the_site_are_allowed() {
    let site = scratch("inner-link");
    fs::create_dir_all(site.join("shared")).unwrap();
    fs::write(site.join("shared/real.adoc"), "Shared.\n").unwrap();
    symlink("shared/real.adoc", site.join("link.adoc")).unwrap();
    fs::write(site.join("page.adoc"), "= P\n\ninclude::link.adoc[]\n").unwrap();

    let (includes, parsed) = parse_page(&site, &site.join("page.adoc"));
    assert!(include_problems(&parsed.unwrap()).is_empty());
    let record = &includes.records()[0];
    assert_eq!(record.outcome, Outcome::Loaded);
    assert_eq!(
        record.resolved,
        fs::canonicalize(site.join("shared/real.adoc")).unwrap()
    );
}

#[test]
fn a_missing_file_in_a_symlinked_directory_outside_is_refused() {
    let base = scratch("dir-link");
    let site = base.join("site");
    fs::create_dir_all(base.join("elsewhere")).unwrap();
    fs::create_dir_all(&site).unwrap();
    symlink("../elsewhere", site.join("linked")).unwrap();
    fs::write(
        site.join("page.adoc"),
        "= P\n\ninclude::linked/missing.adoc[]\n",
    )
    .unwrap();

    let (includes, _) = parse_page(&site, &site.join("page.adoc"));
    assert_eq!(
        outcomes(&includes),
        [(
            "missing.adoc".to_owned(),
            Outcome::Refused(Refusal::SymlinkOutsideSite)
        )]
    );
}

#[test]
fn a_site_directory_reached_through_a_symlink_works() {
    let base = scratch("site-link");
    fs::create_dir_all(base.join("real")).unwrap();
    symlink("real", base.join("site")).unwrap();
    let site = base.join("site");
    fs::write(
        site.join("page.adoc"),
        "= P\n\ninclude::part.adoc[]\n\ninclude::gone.adoc[]\n",
    )
    .unwrap();
    fs::write(site.join("part.adoc"), "Part.\n").unwrap();

    let (includes, _) = parse_page(&site, &site.join("page.adoc"));
    assert_eq!(
        outcomes(&includes),
        [
            ("part.adoc".to_owned(), Outcome::Loaded),
            ("gone.adoc".to_owned(), Outcome::NotFound)
        ]
    );
}

#[test]
fn remote_includes_are_not_fetched() {
    let site = scratch("remote");
    fs::write(
        site.join("page.adoc"),
        "= P\n\ninclude::https://example.com/x.adoc[]\n",
    )
    .unwrap();

    let (includes, parsed) = parse_page(&site, &site.join("page.adoc"));
    let parsed = parsed.unwrap();
    // Without `allow-uri-read`, which site.toml can't set, acdc doesn't ask
    // the provider for a URL. It warns at the include line instead.
    assert!(includes.records().is_empty(), "{:?}", includes.records());
    let warning = parsed
        .warnings()
        .iter()
        .find(|warning| warning.to_string().contains("URI access is disabled"))
        .expect("a warning for the remote include");
    assert_eq!(warning.location.as_ref().unwrap().location.start.line, 3);
}

#[test]
fn the_budget_error_names_the_site_toml_key() {
    let site = scratch("budget");
    fs::write(site.join("big.adoc"), "x".repeat(100)).unwrap();
    fs::write(site.join("page.adoc"), "= P\n\ninclude::big.adoc[]\n").unwrap();

    let includes = SiteIncludes::new(&site).unwrap();
    let options = options(
        &includes,
        "title = \"S\"\n[includes]\nmax_total_bytes = 10\n",
    );
    let error = parse_file(site.join("page.adoc"), &options).expect_err("over budget");
    let advice = include_limit_advice(&error).expect("advice");
    assert!(advice.contains("includes.max_total_bytes"), "{advice}");
    assert!(
        advice.contains("lines=") && advice.contains("tag="),
        "{advice}"
    );
}

#[test]
fn the_selection_limit_error_suggests_selecting_less() {
    let site = scratch("selection");
    let line = format!("{}\n", "x".repeat(1023));
    fs::write(site.join("huge.adoc"), line.repeat(11 * 1024)).unwrap();
    fs::write(site.join("page.adoc"), "= P\n\ninclude::huge.adoc[]\n").unwrap();

    let includes = SiteIncludes::new(&site).unwrap();
    let options = options(
        &includes,
        "title = \"S\"\n[includes]\nmax_total_bytes = 1000000000\n",
    );
    let error = parse_file(site.join("page.adoc"), &options).expect_err("too large");
    let advice = include_limit_advice(&error).expect("advice");
    assert!(
        advice.contains("10 MiB") && advice.contains("tag="),
        "{advice}"
    );
}

#[test]
fn other_errors_get_no_include_advice() {
    let site = scratch("other");
    let includes = SiteIncludes::new(&site).unwrap();
    let error = parse_file(
        site.join("nope.adoc"),
        &options(&includes, "title = \"S\"\n"),
    )
    .expect_err("missing page");
    assert_eq!(include_limit_advice(&error), None);
}

/// The sandbox is the site directory, so a Page in the content folder can
/// include real source from elsewhere in the site, but nothing outside it.
#[test]
fn pages_can_include_files_outside_the_content_folder() {
    let base = scratch("site-dir");
    let site = base.join("site");
    fs::create_dir_all(site.join("content/posts")).unwrap();
    fs::create_dir_all(site.join("tools")).unwrap();
    fs::write(site.join("tools/script.py"), "print('hi')\n").unwrap();
    fs::write(base.join("secret.txt"), "secret\n").unwrap();
    fs::write(
        site.join("content/posts/page.adoc"),
        "= P\n\n----\ninclude::../../tools/script.py[]\n----\n\ninclude::../../../secret.txt[]\n",
    )
    .unwrap();

    let (includes, _) = parse_page(&site, &site.join("content/posts/page.adoc"));
    assert_eq!(
        outcomes(&includes),
        [
            ("script.py".to_owned(), Outcome::Loaded),
            (
                "secret.txt".to_owned(),
                Outcome::Refused(Refusal::OutsideSite)
            ),
        ]
    );
}
