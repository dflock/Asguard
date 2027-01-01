//! `asguard config` with the author's site settings.

use std::process::{Command, Output};

fn asguard(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_asguard"))
        .args([
            "--site",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/site"),
        ])
        .args(args)
        .output()
        .expect("run asguard")
}

fn stdout(args: &[&str]) -> String {
    let output = asguard(args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("UTF-8")
}

#[test]
fn publish_profile_changes_url_and_turns_on_feeds() {
    let base = stdout(&["config"]);
    assert!(base.contains("url = \"http://duncanlock.test/\""), "{base}");
    assert!(base.contains("feeds = false"), "{base}");

    let publish = stdout(&["config", "--profile", "publish"]);
    assert!(
        publish.contains("url = \"https://duncanlock.net/\""),
        "{publish}"
    );
    assert!(publish.contains("feeds = true"), "{publish}");
    assert!(publish.contains("sitemap = true"), "{publish}");
}

#[test]
fn profiles_combine_with_commas_or_repeats() {
    let commas = stdout(&["config", "--profile", "publish,draft"]);
    let repeated = stdout(&["config", "-p", "publish", "-p", "draft"]);
    assert_eq!(commas, repeated);
    assert!(
        commas.contains("profiles = [\"publish\", \"draft\"]"),
        "{commas}"
    );
    assert!(commas.contains("publish_drafts = true"), "{commas}");
}

#[test]
fn unknown_profile_fails() {
    let output = asguard(&["config", "--profile", "nope"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown Profile `nope`"), "{stderr}");
}

#[test]
fn config_errors_can_be_json() {
    let output = asguard(&["config", "--log-format", "json", "--profile", "nope"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr,
        concat!(
            r#"{"severity":"error","code":"unknown-profile","#,
            r#""message":"unknown Profile `nope`; the site defines `draft`, `publish`","#,
            r#""file":null,"line":null,"column":null,"advice":null,"included_from":[]}"#,
            "\n"
        )
    );
}

#[test]
fn failure_level_values_are_checked() {
    assert!(
        asguard(&["config", "--failure-level", "warning"])
            .status
            .success()
    );
    let output = asguard(&["config", "--failure-level", "fatal"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("use `error`, `warn` or `none`"), "{stderr}");
}

#[test]
fn cli_attributes_are_locked_or_soft() {
    let text = stdout(&["config", "-a", "edition=cli", "--attribute", "note=x@"]);
    assert!(
        text.contains("[locked_attributes]\nedition = \"cli\""),
        "{text}"
    );
    assert!(text.contains("[soft_attributes]\nnote = \"x\""), "{text}");

    let output = asguard(&["config", "-a", "site-title=x"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("cli-attribute"), "{stderr}");
    assert!(
        stderr.contains("attribute `site-title` is set by Asguard"),
        "{stderr}"
    );
}

#[test]
fn files_lists_each_kind() {
    assert_eq!(
        stdout(&["files"]),
        "page\tindex.adoc\npartial\tpartials/note.adoc\n"
    );
    assert_eq!(stdout(&["files", "--kind", "page"]), "page\tindex.adoc\n");
    assert_eq!(
        stdout(&["files", "--kind", "static-file", "--ignored"]),
        "ignored\t.gitkeep\n"
    );
    let output = asguard(&["files", "--kind", "post"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown-kind"));
}

#[test]
fn build_writes_the_site() {
    let fixture = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/site"));
    let site = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-build");
    let _ = std::fs::remove_dir_all(&site);
    for file in [
        "site.toml",
        "content/index.adoc",
        "content/partials/note.adoc",
    ] {
        std::fs::create_dir_all(site.join(file).parent().unwrap()).unwrap();
        std::fs::copy(fixture.join(file), site.join(file)).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_asguard"))
        .arg("--site")
        .arg(&site)
        .args(["build", "-a", "greeting=Hi"])
        .output()
        .expect("run asguard");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.starts_with("Wrote 1 Page, copied 0 files (0 already up to date) to "),
        "{stdout}"
    );
    let html = std::fs::read_to_string(site.join("output/index.html")).unwrap();
    assert!(html.contains("<h1>Home</h1>"), "{html}");
    assert!(!site.join("output/partials").exists());

    // Drafts aren't written without the `draft` Profile, and the summary
    // says so.
    std::fs::write(
        site.join("content/wip.adoc"),
        "= WIP\n:page-draft:\n\nSoon.\n",
    )
    .unwrap();
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_asguard"))
            .arg("--site")
            .arg(&site)
            .args(args)
            .output()
            .expect("run asguard");
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let stdout = run(&["build"]);
    assert!(
        stdout.starts_with("Wrote 1 Page (1 Draft not published), copied 0 files"),
        "{stdout}"
    );
    assert!(!site.join("output/wip").exists());
    let stdout = run(&["--profile", "draft", "build"]);
    assert!(
        stdout.starts_with("Wrote 2 Pages, copied 0 files"),
        "{stdout}"
    );
    assert!(site.join("output/wip/index.html").is_file());

    // `--timings` adds one line, which `tools/perf/perf.py` reads.
    let stdout = run(&["build", "--timings"]);
    let timings = stdout.lines().nth(1).unwrap_or_default();
    let phases: Vec<&str> = timings
        .strip_prefix("Timings: ")
        .unwrap_or_else(|| panic!("{stdout}"))
        .split(", ")
        .map(|phase| {
            let (name, ms) = phase.rsplit_once(' ').unwrap().0.rsplit_once(' ').unwrap();
            assert!(ms.parse::<f64>().is_ok(), "{timings}");
            name
        })
        .collect();
    assert_eq!(
        phases,
        [
            "Site Model",
            "checks",
            "rendering",
            "copying",
            "build",
            "diagnostics"
        ]
    );
}

#[test]
fn check_reports_problems_and_writes_nothing() {
    let site = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-check");
    let _ = std::fs::remove_dir_all(&site);
    std::fs::create_dir_all(site.join("content")).unwrap();
    std::fs::write(site.join("site.toml"), "title = \"S\"\n").unwrap();
    std::fs::write(
        site.join("content/index.adoc"),
        "= Home\n\nxref:missing.adoc[]\n",
    )
    .unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_asguard"))
            .arg("--site")
            .arg(&site)
            .args(args)
            .output()
            .expect("run asguard")
    };
    let output = run(&["check"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stdout}");
    assert_eq!(stdout, "Checked 1 Page: 1 error, 0 warnings\n");
    assert!(stderr.contains("broken-xref"), "{stderr}");
    assert!(!site.join("output").exists());

    let output = run(&["check", "--failure-level", "none"]);
    assert!(output.status.success());
}
