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
