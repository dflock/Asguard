//! Issue #18: Word Count and reading time.

use std::{
    fs,
    path::{Path, PathBuf},
};

use asguard_core::config;
use asguard_render::build::{Report, build, index};

fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("words-{name}"));
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(site.join("content")).unwrap();
    for (path, text) in files {
        let path = site.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    site
}

fn indexed(site: &Path) -> Report {
    index(&config::load(site, &[]).unwrap(), site)
}

/// Each Page's source and Word Count.
fn counts(report: &Report) -> Vec<(String, usize)> {
    report
        .site
        .pages
        .iter()
        .map(|page| (page.source.display().to_string(), page.word_count))
        .collect()
}

#[test]
fn the_words_a_reader_reads_are_counted() {
    // Every Page's title is one word, so each count is 1 plus the case.
    let site = site(
        "rule",
        &[
            ("site.toml", "title = \"S\"\n"),
            ("content/a-paragraph.adoc", "= T\n\nOne two three.\n"),
            (
                "content/b-code-and-comments.adoc",
                "= T\n\n----\ncode words here\n----\n\n....\nliteral words\n....\n\n\
                 ++++\n<b>raw words</b>\n++++\n\n////\na comment\n////\n\n// a line comment\n",
            ),
            (
                "content/c-footnotes.adoc",
                "= T\n\nAlpha.footnote:n[one two three] Beta.footnote:n[]\n",
            ),
            ("content/d-monospace.adoc", "= T\n\nx `c d` y\n"),
            (
                "content/e-captions.adoc",
                "= T\n\n.Caption words\n----\ncode\n----\n\n.Figure caption\nimage::a.png[Alt text here]\n",
            ),
            (
                "content/f-inline-image.adoc",
                "= T\n\nsee image:b.png[alt words] now\n",
            ),
            (
                "content/g-lists-and-tables.adoc",
                "= T\n\n* one\n* two\n\nterm:: def words\n\n|===\n|cell a |cell b\n|===\n",
            ),
            (
                "content/h-quote.adoc",
                "= T\n\n[quote, Ada Lovelace, Notes]\n____\nQuote body\n____\n",
            ),
            (
                "content/i-verse.adoc",
                "= T\n\n[verse, Someone]\n____\nline one\nline two\n____\n",
            ),
            ("content/j-punctuation.adoc", "= T\n\na — b … & -\n"),
            (
                "content/k-include.adoc",
                "= T\n\ninclude::_part.adoc[]\n\nifdef::nope[hidden words]\n",
            ),
            ("content/_part.adoc", "Three included words.\n"),
            (
                "content/l-passthrough-and-index.adoc",
                "= T\n\na +++<b>raw</b>+++ b (((hidden, term))) c ((shown))\n",
            ),
            (
                "content/m-draft-and-metadata.adoc",
                "= T\nAda Lovelace\nv1.0, 2020-01-01: remark\n:page-draft:\n:description: Not counted.\n\nTwo words.\n",
            ),
            (
                "content/n-admonition-and-sidebar.adoc",
                "= T\n\nNOTE: Note text.\n\n****\nSidebar text.\n****\n",
            ),
        ],
    );
    let report = indexed(&site);
    assert_eq!(
        counts(&report),
        [
            ("a-paragraph.adoc", 4),
            // Only the title: code, literal, raw and comment blocks aren't read.
            ("b-code-and-comments.adoc", 1),
            // A footnote counts once, from its definition, not at each marker.
            ("c-footnotes.adoc", 6),
            ("d-monospace.adoc", 5),
            // Captions count, the alt text doesn't.
            ("e-captions.adoc", 5),
            ("f-inline-image.adoc", 3),
            ("g-lists-and-tables.adoc", 10),
            // The body, the attribution and the citation.
            ("h-quote.adoc", 6),
            ("i-verse.adoc", 6),
            // Tokens without a letter or digit aren't words.
            ("j-punctuation.adoc", 3),
            // Included text counts; text a conditional leaves out doesn't.
            ("k-include.adoc", 4),
            // Raw passthroughs and concealed index terms don't count; a
            // visible index term does.
            ("l-passthrough-and-index.adoc", 5),
            // Drafts are counted; the author, revision line and attribute
            // entries aren't.
            ("m-draft-and-metadata.adoc", 3),
            ("n-admonition-and-sidebar.adoc", 5),
        ]
        .map(|(source, count)| (source.to_owned(), count))
    );
}

#[test]
fn templates_get_word_count_and_reading_minutes() {
    let site = site(
        "templates",
        &[
            ("site.toml", "title = \"S\"\nwords_per_minute = 2\n"),
            (
                "templates/page.html",
                "{{ page.word_count }} words, {{ page.reading_minutes }} min",
            ),
            ("content/a.adoc", "= T\n\nOne two three four.\n"),
            ("content/b.adoc", "= T\n"),
        ],
    );
    let report = build(&config::load(&site, &[]).unwrap(), &site);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let read = |path: &str| fs::read_to_string(site.join("output").join(path)).unwrap();
    assert_eq!(read("a/index.html"), "5 words, 3 min");
    assert_eq!(read("b/index.html"), "1 words, 1 min");
}

#[test]
fn words_per_minute_must_be_positive() {
    let site = site(
        "zero",
        &[("site.toml", "title = \"S\"\nwords_per_minute = 0\n")],
    );
    let err = config::load(&site, &[]).unwrap_err().to_string();
    assert!(err.contains("nonzero"), "{err}");
}
