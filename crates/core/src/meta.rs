//! Page metadata from the AsciiDoc header (plan v5 §4 "Header as metadata",
//! issue #7). There is no front matter: the title, author line, revision line
//! and attribute entries are the metadata.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use acdc_converters_core::{InlineTextTransform, author_name, document_attribute_text};
use acdc_parser::ast::{DocumentAttributesRef, DocumentRef};
use jiff::{
    ZonedDateTime,
    civil::{Date, DateTime, Time},
    tz::{Offset, TimeZone},
};
use serde::{Serialize, Serializer};

use crate::{
    collections::{Membership, date_prefix},
    config::SiteConfig,
    diagnostics::{Diagnostic, Severity},
    taxonomy::{slugify, split_tags},
};

/// The prefix of Page attributes, which templates see without it.
pub const PAGE_PREFIX: &str = "page-";

/// What a Page's header says about it. Templates see it as `page`, with
/// dates as RFC 3339 text such as `2024-05-08T14:30:00-07:00`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PageMeta {
    /// The title as plain text, with the subtitle joined back on after `: `.
    /// `None` when the Page has no title.
    pub title: Option<String>,
    /// From the header's author line or `:author:`, or else the site's
    /// `author`.
    pub authors: Vec<Author>,
    /// `:page-slug:`, or the file name without its extension. In a
    /// Collection, a date at the start of the file name isn't part of it.
    pub slug: String,
    /// `:description:`.
    pub description: Option<String>,
    /// `:keywords:`, split at commas.
    pub keywords: Vec<String>,
    /// The Tags, by their display names (see [`crate::taxonomy`]), in the
    /// order written. Until the Site Model has every Page, they're as
    /// written.
    pub tags: Vec<String>,
    /// `:page-tags:` split on `;` if it has one, or else on `,`, or else
    /// the keywords. One of each Tag, by slug, and none with an empty slug.
    #[serde(skip)]
    pub written_tags: Vec<String>,
    /// The slug of each of `written_tags`.
    pub tag_slugs: Vec<String>,
    /// The Category's display name. Only a Page in a Collection has one:
    /// `:page-category:`, or else the first folder below the Collection's.
    pub category: Option<String>,
    /// The Category as written.
    #[serde(skip)]
    pub written_category: Option<String>,
    /// The Category's slug.
    pub category_slug: Option<String>,
    /// `:page-draftdate:`, in the site time zone.
    #[serde(serialize_with = "rfc3339")]
    pub draftdate: Option<ZonedDateTime>,
    /// `:page-pubdate:`, in the site time zone. In a Collection, a date at
    /// the start of the file name is the default, at midnight.
    #[serde(serialize_with = "rfc3339")]
    pub pubdate: Option<ZonedDateTime>,
    /// `revdate`, from `:revdate:` or the revision line, in the site time zone.
    #[serde(serialize_with = "rfc3339")]
    pub revdate: Option<ZonedDateTime>,
    /// `revnumber`, for versioned docs.
    pub revnumber: Option<String>,
    /// `revremark`, a note on what changed.
    pub revremark: Option<String>,
    /// `:page-draft:` is set.
    pub draft: bool,
    /// `:page-unlisted:` is set.
    pub unlisted: bool,
    /// Every `page-*` attribute at the end of the header, without the prefix
    /// (`:page-layout: review` is `layout`).
    pub attributes: BTreeMap<String, String>,
    /// The name of the Collection the Page is in, from where it is, not its
    /// header.
    pub collection: Option<String>,
    /// The date a Collection's `permalink` uses, as it's written: the
    /// pubdate's, or a Draft's draftdate's. Not in the site time zone, so
    /// `2024-01-04 00:32:59+00:00` is the 4th.
    #[serde(skip)]
    pub url_date: Option<Date>,
}

/// One author.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Author {
    /// The full name.
    pub name: String,
    /// The email address, if the header gives one.
    pub email: Option<String>,
}

#[expect(clippy::ref_option, reason = "serde's serialize_with passes `&Option`")]
pub(crate) fn rfc3339<S: Serializer>(
    date: &Option<ZonedDateTime>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match date {
        Some(date) => serializer.collect_str(&date.strftime("%Y-%m-%dT%H:%M:%S%:z")),
        None => serializer.serialize_none(),
    }
}

/// Read the metadata of `doc`, the parse of the Page at `page`. `source` is
/// the Page's text, used to locate problems. `collection` is the Collection
/// the Page is in. Problems with dates, Tags and the Category come back as
/// diagnostics.
#[must_use]
pub fn page_meta(
    doc: DocumentRef<'_>,
    page: &Path,
    source: &str,
    site: &SiteConfig,
    collection: Option<&Membership<'_>>,
) -> (PageMeta, Vec<Diagnostic>) {
    let attributes = doc.attributes();
    let text = |name: &str| {
        document_attribute_text(attributes.get(name))
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    let mut diagnostics = Vec::new();
    let tz = site.time_zone();
    let mut date = |name: &str| {
        let value = text(name)?;
        match parse_date(&value, &tz) {
            Ok(date) => Some(date),
            Err(reason) => {
                diagnostics.push(locate_entry(
                    Diagnostic::new(
                        Severity::Error,
                        "invalid-date",
                        format!("`{name}` isn't a date: {reason}"),
                    )
                    .with_advice(
                        "Write dates as `2024-05-08`, `2024-05-08 14:30` or `2024-05-08 14:30:00-07:00`. Without an offset, the time is in the site's `timezone`.",
                    ),
                    page,
                    source,
                    name,
                ));
                None
            }
        }
    };
    let draftdate = date("page-draftdate");
    let mut pubdate = date("page-pubdate");
    let revdate = date("revdate");
    // The dates as written, for permalinks.
    let written = |name: &str, parsed: Option<&ZonedDateTime>| {
        parsed
            .and(text(name))
            .and_then(|value| written_date(&value))
    };
    let draft = is_set(attributes, "page-draft");
    let mut url_date = written("page-pubdate", pubdate.as_ref()).or_else(|| {
        draft
            .then(|| written("page-draftdate", draftdate.as_ref()))
            .flatten()
    });
    let stem = file_stem(page);
    let prefix = collection.and_then(|_| date_prefix(&stem));
    if let Some((prefixed, _)) = prefix
        && pubdate.is_none()
    {
        pubdate = prefixed.to_zoned_datetime(tz.clone()).ok();
        url_date = Some(prefixed);
    }

    diagnostics.extend(
        date_order(draftdate.as_ref(), pubdate.as_ref(), revdate.as_ref())
            .into_iter()
            .map(|(name, diagnostic)| locate_entry(diagnostic, page, source, name)),
    );

    let keywords = list(text("keywords").as_deref());
    let terms = Terms::new(&text, &keywords, collection, |diagnostic, entry| {
        diagnostics.push(locate_entry(diagnostic, page, source, entry));
    });
    let meta = PageMeta {
        title: title(doc),
        authors: authors(doc, site),
        slug: text("page-slug").unwrap_or_else(|| match prefix {
            Some((_, rest)) => rest.to_owned(),
            None => stem.clone(),
        }),
        description: text("description"),
        keywords,
        tags: terms.tags.clone(),
        written_tags: terms.tags,
        tag_slugs: terms.tag_slugs,
        category: terms.category.clone(),
        written_category: terms.category,
        category_slug: terms.category_slug,
        draftdate,
        pubdate,
        revdate,
        revnumber: text("revnumber"),
        revremark: text("revremark"),
        draft,
        unlisted: is_set(attributes, "page-unlisted"),
        attributes: page_attributes(attributes),
        collection: collection.map(|collection| collection.name.to_owned()),
        url_date,
    };
    (meta, diagnostics)
}

/// A `date-order` warning for each pair of dates that's out of order, with
/// the name of the entry to point at.
fn date_order(
    draftdate: Option<&ZonedDateTime>,
    pubdate: Option<&ZonedDateTime>,
    revdate: Option<&ZonedDateTime>,
) -> Vec<(&'static str, Diagnostic)> {
    [
        (draftdate, pubdate, "page-draftdate", "page-pubdate"),
        (pubdate, revdate, "page-pubdate", "revdate"),
    ]
    .into_iter()
    .filter_map(|(earlier, later, earlier_name, later_name)| {
        let (Some(earlier), Some(later)) = (earlier, later) else {
            return None;
        };
        (earlier > later).then(|| {
            let message = format!(
                "`{earlier_name}` ({}) is after `{later_name}` ({})",
                earlier.date(),
                later.date()
            );
            (
                earlier_name,
                Diagnostic::new(Severity::Warning, "date-order", message),
            )
        })
    })
    .collect()
}

/// The header's authors, or else the site's `author`.
fn authors(doc: DocumentRef<'_>, site: &SiteConfig) -> Vec<Author> {
    let mut authors: Vec<Author> = doc.header().map_or_default(|header| {
        header
            .authors()
            .map(|author| Author {
                name: author_name(author),
                email: author.email().map(str::to_owned),
            })
            .filter(|author| !author.name.is_empty())
            .collect()
    });
    if authors.is_empty()
        && let Some(name) = &site.author
    {
        authors.push(Author {
            name: name.clone(),
            email: None,
        });
    }
    authors
}

/// The title as plain text: `InlineTextTransform` with rendered text and
/// decoded character references. acdc splits a title at its last `: `, so the
/// subtitle is joined back on (S2).
fn title(doc: DocumentRef<'_>) -> Option<String> {
    let header = doc.header()?;
    let transform = InlineTextTransform::default()
        .rendered()
        .decode_char_refs(true);
    let mut title = transform.content_to_string(header.title()?);
    if let Some(subtitle) = header.subtitle() {
        title.push_str(": ");
        title.push_str(&transform.content_to_string(subtitle));
    }
    let title = title.trim().to_owned();
    (!title.is_empty()).then_some(title)
}

fn is_set(attributes: DocumentAttributesRef<'_>, name: &str) -> bool {
    attributes
        .get(name)
        .is_some_and(|value| value.is_presence() || value.as_str().is_some())
}

fn page_attributes(attributes: DocumentAttributesRef<'_>) -> BTreeMap<String, String> {
    attributes
        .iter()
        .filter_map(|(name, value)| {
            let key = name.strip_prefix(PAGE_PREFIX)?;
            let value = document_attribute_text(Some(value))?;
            Some((key.to_owned(), value.to_owned()))
        })
        .collect()
}

/// A Page's Tags and Category as written, with their slugs.
struct Terms {
    tags: Vec<String>,
    tag_slugs: Vec<String>,
    category: Option<String>,
    category_slug: Option<String>,
}

impl Terms {
    /// From the header's `text`, the Page's `keywords` and its Collection.
    /// Each problem goes to `report`, with the entry to point at.
    fn new(
        text: &impl Fn(&str) -> Option<String>,
        keywords: &[String],
        collection: Option<&Membership<'_>>,
        mut report: impl FnMut(Diagnostic, &str),
    ) -> Self {
        let (written, entry) = match text("page-tags") {
            Some(tags) => (split_tags(&tags), "page-tags"),
            None => (keywords.to_vec(), "keywords"),
        };
        let mut tags = Vec::new();
        let mut tag_slugs = Vec::new();
        for tag in written {
            let slug = slugify(&tag);
            if slug.is_empty() {
                report(empty_slug("Tag", &tag), entry);
            } else if !tag_slugs.contains(&slug) {
                tags.push(tag);
                tag_slugs.push(slug);
            }
        }
        let written = text("page-category");
        let category = match (collection, written) {
            (Some(_), Some(category)) => Some(category),
            (Some(collection), None) => collection.subfolder.clone(),
            (None, Some(category)) => {
                report(
                    Diagnostic::new(
                        Severity::Warning,
                        "category-outside-collection",
                        format!(
                            "this Page isn't in a Collection, so its Category `{category}` is ignored"
                        ),
                    )
                    .with_advice(
                        "Only a Collection's Pages have Categories. Move the Page into a Collection's folder, or remove `:page-category:`.",
                    ),
                    "page-category",
                );
                None
            }
            (None, None) => None,
        };
        let (category, category_slug) = match category {
            Some(category) => {
                let slug = slugify(&category);
                if slug.is_empty() {
                    report(empty_slug("Category", &category), "page-category");
                    (None, None)
                } else {
                    (Some(category), Some(slug))
                }
            }
            None => (None, None),
        };
        Self {
            tags,
            tag_slugs,
            category,
            category_slug,
        }
    }
}

fn empty_slug(kind: &str, value: &str) -> Diagnostic {
    Diagnostic::new(
        Severity::Warning,
        "empty-slug",
        format!("the {kind} `{value}` has no letters or digits for a slug, so it's ignored"),
    )
}

/// Comma-separated values, trimmed, without empty ones.
fn list(value: Option<&str>) -> Vec<String> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

fn file_stem(page: &Path) -> String {
    page.file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned())
}

/// Point a diagnostic at the `:name:` (or unset) entry in the file's source,
/// if it's there. It may come from an include or a default instead.
#[must_use]
pub fn locate_entry(diagnostic: Diagnostic, page: &Path, source: &str, name: &str) -> Diagnostic {
    let entries = [
        format!(":{name}:"),
        format!(":{name}!:"),
        format!(":!{name}:"),
    ];
    let line = source
        .lines()
        .position(|line| entries.iter().any(|entry| line.starts_with(entry.as_str())))
        .and_then(|index| u32::try_from(index + 1).ok());
    if let Some(line) = line {
        return diagnostic.at(page, line, 1);
    }
    let mut diagnostic = diagnostic;
    diagnostic.place = Some(crate::diagnostics::Place {
        file: PathBuf::from(page),
        line: None,
        column: None,
    });
    diagnostic
}

/// Parse a date, with an optional time and offset, into the site time zone.
///
/// Accepted: `2024-05-08` (midnight), `2024-05-08 14:30`, `2024-05-08
/// 14:30:00` or `2024-05-08T14:30:00.250`, each optionally followed by an
/// offset: `Z`, `-07:00`, `-0700` or `-07`, with or without a space before
/// it. Month, day and hour may have one digit. Without an offset, the time is
/// in `tz`.
///
/// # Errors
///
/// Returns what's wrong with `value`.
pub fn parse_date(value: &str, tz: &TimeZone) -> Result<ZonedDateTime, String> {
    let value = value.trim();
    let (date_part, rest) = match value.find([' ', 'T']) {
        Some(index) => (&value[..index], value[index + 1..].trim_start()),
        None => (value, ""),
    };
    let date = parse_civil_date(date_part)?;
    if rest.is_empty() {
        return date
            .to_zoned_datetime(tz.clone())
            .map_err(|err| format!("{err}"));
    }
    let offset_at = rest.find(['Z', 'z', '+', '-', ' ']).unwrap_or(rest.len());
    let time = parse_time(rest[..offset_at].trim_end())?;
    let offset = parse_offset(&rest[offset_at..])?;
    let datetime = DateTime::from_parts(date, time);
    match offset {
        Some(offset) => offset
            .to_timestamp(datetime)
            .map(|timestamp| timestamp.to_zoned_datetime(tz.clone()))
            .map_err(|err| format!("{err}")),
        None => datetime
            .to_zoned_datetime(tz.clone())
            .map_err(|err| format!("{err}")),
    }
}

/// The date part of a date [`parse_date`] accepts, as it's written, before
/// any offset moves it into the site time zone.
#[must_use]
pub fn written_date(value: &str) -> Option<Date> {
    let value = value.trim();
    let date_part = value
        .find([' ', 'T'])
        .map_or(value, |index| &value[..index]);
    parse_civil_date(date_part).ok()
}

fn number<T: std::str::FromStr>(
    part: &str,
    what: &str,
    digits: std::ops::RangeInclusive<usize>,
) -> Result<T, String> {
    if digits.contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit()) {
        part.parse().map_err(|_| format!("bad {what} `{part}`"))
    } else {
        Err(format!("bad {what} `{part}`"))
    }
}

fn parse_civil_date(text: &str) -> Result<Date, String> {
    let mut parts = text.split('-');
    let (Some(year), Some(month), Some(day), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(format!("expected a date like `2024-05-08`, not `{text}`"));
    };
    Date::new(
        number(year, "year", 4..=4)?,
        number(month, "month", 1..=2)?,
        number(day, "day", 1..=2)?,
    )
    .map_err(|err| format!("{err}"))
}

fn parse_time(text: &str) -> Result<Time, String> {
    let (clock, fraction) = text.split_once('.').unwrap_or((text, ""));
    let mut parts = clock.split(':');
    let (Some(hour), Some(minute), second, None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(format!(
            "expected a time like `14:30` or `14:30:00`, not `{text}`"
        ));
    };
    let nanos = if fraction.is_empty() {
        0
    } else {
        let digits: i32 = number(fraction, "fraction of a second", 1..=9)?;
        let scale = 10_i32.pow(9 - u32::try_from(fraction.len()).unwrap_or(9));
        digits * scale
    };
    Time::new(
        number(hour, "hour", 1..=2)?,
        number(minute, "minute", 2..=2)?,
        second.map_or(Ok(0), |second| number(second, "second", 2..=2))?,
        nanos,
    )
    .map_err(|err| format!("{err}"))
}

fn parse_offset(text: &str) -> Result<Option<Offset>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.eq_ignore_ascii_case("z") {
        return Ok(Some(Offset::UTC));
    }
    let bad = || format!("expected an offset like `Z`, `-07:00` or `-0700`, not `{text}`");
    let (sign, digits) = match text.as_bytes()[0] {
        b'+' => (1, &text[1..]),
        b'-' => (-1, &text[1..]),
        _ => return Err(bad()),
    };
    let digits = digits.replace(':', "");
    let (hours, minutes) = match digits.len() {
        2 => (&digits[..], "00"),
        4 => (&digits[..2], &digits[2..]),
        _ => return Err(bad()),
    };
    let hours: i32 = number(hours, "offset", 2..=2).map_err(|_| bad())?;
    let minutes: i32 = number(minutes, "offset", 2..=2).map_err(|_| bad())?;
    if hours > 25 || minutes > 59 {
        return Err(bad());
    }
    Offset::from_seconds(sign * (hours * 3600 + minutes * 60))
        .map(Some)
        .map_err(|err| format!("{err}"))
}

#[cfg(test)]
mod tests;
