use std::path::Path;

use jiff::{civil, tz::TimeZone};

use super::{Author, PageMeta, page_meta, parse_date};
use crate::{collections::Membership, config, diagnostics::Diagnostic, parse::parser_options};

fn vancouver() -> TimeZone {
    TimeZone::get("America/Vancouver").unwrap()
}

/// The date in the site time zone, as `YYYY-MM-DDTHH:MM:SS±HH:MM`.
fn date(value: &str) -> String {
    let zoned = parse_date(value, &vancouver()).unwrap_or_else(|err| panic!("{value}: {err}"));
    zoned.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

#[test]
fn dates_in_the_forms_the_site_uses() {
    for (value, expected) in [
        ("2024-05-08", "2024-05-08T00:00:00-07:00"),
        ("2013-04-20 14:49", "2013-04-20T14:49:00-07:00"),
        ("2022-05-8 08:27:48-07:00", "2022-05-08T08:27:48-07:00"),
        ("2021-01-10 10:00:00", "2021-01-10T10:00:00-08:00"),
        ("2021-06-16 20:43:05-07:00", "2021-06-16T20:43:05-07:00"),
        ("2013-06-12 14:49:42-0700", "2013-06-12T14:49:42-07:00"),
        ("2020-12-27 23:13:51 -0700", "2020-12-27T22:13:51-08:00"),
        ("2022-10-18 20:00-08:00", "2022-10-18T21:00:00-07:00"),
        ("2024-01-30 21:50:59Z", "2024-01-30T13:50:59-08:00"),
        ("2024-01-30T21:50:59.5+01", "2024-01-30T12:50:59-08:00"),
    ] {
        assert_eq!(date(value), expected, "{value}");
    }
}

#[test]
fn bad_dates_say_why() {
    for (value, reason) in [
        ("2021-06-16 20:43:05T-07:00", "bad second `05T`"),
        ("May 8, 2024", "expected a date like `2024-05-08`"),
        ("2024-13-01", "month"),
        ("2024-05-08 25:00", "hour"),
        ("2024-05-08 14:30 PST", "expected an offset"),
    ] {
        let err = parse_date(value, &vancouver()).expect_err(value);
        assert!(err.contains(reason), "{value}: {err}");
    }
}

const SITE: &str = "title = \"S\"\ntimezone = \"America/Vancouver\"\nauthor = \"Site Author\"\n";

fn meta(source: &str) -> (PageMeta, Vec<Diagnostic>) {
    meta_at(source, "content/my-post.adoc", None)
}

fn meta_at(source: &str, page: &str, collection: Option<&str>) -> (PageMeta, Vec<Diagnostic>) {
    meta_in(source, page, collection, None)
}

/// In the Collection `collection`, below its folder in `subfolder`.
fn meta_in(
    source: &str,
    page: &str,
    collection: Option<&str>,
    subfolder: Option<&str>,
) -> (PageMeta, Vec<Diagnostic>) {
    let site = config::parse(SITE, Path::new("site.toml"), &[]).unwrap();
    let options = parser_options(&site).build().unwrap();
    let parsed = acdc_parser::parse(source, &options).unwrap();
    let membership = collection.map(|name| Membership {
        name,
        subfolder: subfolder.map(str::to_owned),
    });
    page_meta(
        parsed.document(),
        Path::new(page),
        source,
        &site,
        membership.as_ref(),
    )
}

#[test]
fn tags_split_on_semicolons_if_there_are_any() {
    let (page, _) = meta("= T\n:page-tags: Nick Cave & Warren Ellis; gigs, live\n\nBody.\n");
    assert_eq!(
        page.written_tags,
        ["Nick Cave & Warren Ellis", "gigs, live"]
    );
    assert_eq!(page.tag_slugs, ["nick-cave-warren-ellis", "gigs-live"]);
    // Keywords only split on commas.
    let (page, _) = meta("= T\n:keywords: a; b, c\n\nBody.\n");
    assert_eq!(page.written_tags, ["a; b", "c"]);
}

#[test]
fn a_tag_repeated_by_slug_is_kept_once_and_an_empty_slug_is_dropped() {
    let (page, diagnostics) = meta("= T\n:page-tags: Rust, rust, !!!, RUST\n\nBody.\n");
    assert_eq!(page.written_tags, ["Rust"]);
    assert_eq!(page.tag_slugs, ["rust"]);
    let codes: Vec<(&str, Option<u32>)> = diagnostics
        .iter()
        .map(|d| {
            (
                d.code.as_str(),
                d.place.as_ref().and_then(|place| place.line),
            )
        })
        .collect();
    assert_eq!(codes, [("empty-slug", Some(2))]);
}

#[test]
fn the_category_is_the_attribute_or_the_subfolder() {
    let page = "content/posts/tech/til/p.adoc";
    let (meta, _) = meta_in("= T\n\nBody.\n", page, Some("blog"), Some("tech"));
    assert_eq!(
        (meta.category.as_deref(), meta.category_slug.as_deref()),
        (Some("tech"), Some("tech"))
    );
    let (meta, _) = meta_in(
        "= T\n:page-category: home & garden\n\nBody.\n",
        page,
        Some("blog"),
        Some("tech"),
    );
    assert_eq!(meta.category_slug.as_deref(), Some("home-garden"));
    // Directly in the Collection's folder: none.
    let (meta, _) = meta_in("= T\n\nBody.\n", "content/posts/p.adoc", Some("blog"), None);
    assert_eq!(meta.category, None);
}

#[test]
fn a_category_outside_a_collection_is_ignored() {
    let (meta, diagnostics) = meta("= T\n:page-category: tech\n\nBody.\n");
    assert_eq!(meta.category, None);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "category-outside-collection");
}

#[test]
fn the_url_date_is_the_pubdate_as_written() {
    // `+00:00` is the 3rd in the site's `America/Vancouver`, but the URL
    // keeps the written 4th, as Pelican did.
    let (page, _) = meta("= T\n:page-pubdate: 2024-01-04 00:32:59+00:00\n\nBody.\n");
    assert_eq!(page.pubdate.unwrap().date(), civil::date(2024, 1, 3));
    assert_eq!(page.url_date, Some(civil::date(2024, 1, 4)));
    // Without an offset, it's in the site time zone anyway.
    let (page, _) = meta_at("= T\n:page-pubdate: 2024-01-04\n\nBody.\n", "p.adoc", None);
    assert_eq!(page.url_date, Some(civil::date(2024, 1, 4)));
}

#[test]
fn a_draft_without_a_pubdate_uses_its_draftdate() {
    let (page, _) = meta("= T\n:page-draft:\n:page-draftdate: 2025-03-02\n\nBody.\n");
    assert_eq!(page.url_date, Some(civil::date(2025, 3, 2)));
    // A Page that isn't a Draft doesn't.
    let (page, _) = meta("= T\n:page-draftdate: 2025-03-02\n\nBody.\n");
    assert_eq!(page.url_date, None);
    // An invalid date is no date.
    let (page, _) = meta("= T\n:page-pubdate: soon\n\nBody.\n");
    assert_eq!(page.url_date, None);
}

#[test]
fn in_a_collection_a_file_name_date_is_the_pubdate_and_not_the_slug() {
    let page = "content/posts/2024-05-08-my-post.adoc";
    let (meta, _) = meta_at("= T\n\nBody.\n", page, Some("blog"));
    assert_eq!(meta.slug, "my-post");
    assert_eq!(meta.collection.as_deref(), Some("blog"));
    assert_eq!(meta.url_date, Some(civil::date(2024, 5, 8)));
    assert_eq!(
        meta.pubdate.unwrap().strftime("%FT%T%:z").to_string(),
        "2024-05-08T00:00:00-07:00"
    );
    // `:page-pubdate:` and `:page-slug:` win.
    let (meta, _) = meta_at(
        "= T\n:page-pubdate: 2024-06-01\n:page-slug: other\n\nBody.\n",
        page,
        Some("blog"),
    );
    assert_eq!(
        (meta.slug.as_str(), meta.url_date),
        ("other", Some(civil::date(2024, 6, 1)))
    );
    // Outside a Collection, the file name is only the slug.
    let (meta, _) = meta_at("= T\n\nBody.\n", page, None);
    assert_eq!(
        (meta.slug.as_str(), meta.pubdate),
        ("2024-05-08-my-post", None)
    );
}

#[test]
fn a_migrated_post() {
    let (meta, diagnostics) = meta(
        "\
= Review: Florence + the Machine Gig, Vancouver 2022
:page-pubdate: 2022-09-21 22:30:00-07:00
:revdate: 2023-01-02
:page-slug: review-florence-gig
:page-tags: music, Sigur Rós,  , gigs
:page-layout: review
:description: A gig review.
:keywords: concerts, live

Body.
",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    assert_eq!(
        meta.title.as_deref(),
        Some("Review: Florence + the Machine Gig, Vancouver 2022")
    );
    assert_eq!(meta.slug, "review-florence-gig");
    assert_eq!(meta.tags, ["music", "Sigur Rós", "gigs"]);
    assert_eq!(meta.keywords, ["concerts", "live"]);
    assert_eq!(meta.description.as_deref(), Some("A gig review."));
    assert_eq!(meta.attributes["layout"], "review");
    assert_eq!(meta.attributes["slug"], "review-florence-gig");
    assert_eq!(meta.pubdate.unwrap().date().to_string(), "2022-09-21");
    assert_eq!(meta.revdate.unwrap().date().to_string(), "2023-01-02");
    assert_eq!(
        meta.authors,
        [Author {
            name: "Site Author".to_owned(),
            email: None
        }]
    );
    assert!(!meta.draft && !meta.unlisted);
}

#[test]
fn header_authors_win_over_the_site_author() {
    let (meta, _) = meta("= T\nAda Lovelace <ada@example.com>; Charles Babbage\n\nBody.\n");
    assert_eq!(
        meta.authors,
        [
            Author {
                name: "Ada Lovelace".to_owned(),
                email: Some("ada@example.com".to_owned())
            },
            Author {
                name: "Charles Babbage".to_owned(),
                email: None
            },
        ]
    );
}

#[test]
fn revision_line_gives_revdate_and_revnumber() {
    let (meta, diagnostics) =
        meta("= T\nAda Lovelace\nv2.1, 2024-03-04: Fixed the examples\n\nBody.\n");
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    assert_eq!(meta.revdate.unwrap().date().to_string(), "2024-03-04");
    assert_eq!(meta.revnumber.as_deref(), Some("2.1"));
    assert_eq!(meta.revremark.as_deref(), Some("Fixed the examples"));
}

#[test]
fn defaults_without_metadata() {
    let (meta, diagnostics) = meta("Just a paragraph.\n");
    assert_eq!(diagnostics, []);
    assert_eq!(meta.title, None);
    assert_eq!(meta.slug, "my-post");
    assert!(meta.tags.is_empty() && meta.pubdate.is_none());
}

#[test]
fn keywords_are_the_fallback_for_tags() {
    let (meta, _) = meta("= T\n:keywords: rust, asciidoc\n\nBody.\n");
    assert_eq!(meta.tags, ["rust", "asciidoc"]);
}

#[test]
fn body_attributes_are_not_page_metadata() {
    let (meta, _) =
        meta("= T\n:page-layout: post\n\nBody.\n\n:page-layout: other\n:page-extra: x\n");
    assert_eq!(meta.attributes["layout"], "post");
    assert!(!meta.attributes.contains_key("extra"));
}

#[test]
fn draft_and_unlisted() {
    let (meta, _) = meta("= T\n:page-draft:\n:page-unlisted:\n\nBody.\n");
    assert!(meta.draft && meta.unlisted);
}

#[test]
fn an_invalid_date_is_an_error_at_its_entry() {
    let (meta, diagnostics) =
        meta("= T\n:page-slug: x\n:page-pubdate: 2021-06-16 20:43:05T-07:00\n\nBody.\n");
    assert!(meta.pubdate.is_none());
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    let error = &diagnostics[0];
    assert_eq!(error.code, "invalid-date");
    assert_eq!(error.place.as_ref().unwrap().line, Some(3));
    assert!(
        error.message.starts_with("`page-pubdate` isn't a date"),
        "{}",
        error.message
    );
}

#[test]
fn dates_out_of_order_warn() {
    let (_, diagnostics) = meta(
        "= T\n:page-draftdate: 2024-02-01\n:page-pubdate: 2024-01-01\n:revdate: 2023-12-01\n\nBody.\n",
    );
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "`page-draftdate` (2024-02-01) is after `page-pubdate` (2024-01-01)",
            "`page-pubdate` (2024-01-01) is after `revdate` (2023-12-01)",
        ]
    );
    assert!(diagnostics.iter().all(|d| d.code == "date-order"));
}

#[test]
fn timezone_is_checked() {
    let err = config::parse(
        "title = \"S\"\ntimezone = \"Mars/Olympus\"\n",
        Path::new("site.toml"),
        &[],
    )
    .unwrap_err()
    .to_string();
    assert!(
        err.starts_with("site.toml:2:12: `timezone` isn't a known IANA time zone"),
        "{err}"
    );
    let utc = config::parse("title = \"S\"\n", Path::new("site.toml"), &[]).unwrap();
    assert_eq!(utc.timezone, "UTC");
}
