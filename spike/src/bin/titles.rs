//! Spike S2: render a document title's inlines as HTML on their own.
//!
//!   cargo run --release --bin titles -- ../refs/content
//!
//! Compares three ways to get a title:
//!   full:  convert the page without `embedded` and cut the `<h1>` out of
//!          `<div id="header">`
//!   mini:  parse a one-line document `= <title source>` with the page's
//!          header attributes, and do the same on that
//!   text:  `InlineTextTransform::rendered()` on the header title, escaped
//! and times `full` against the embedded body render the site needs anyway.

use std::{fs, path::Path, time::Instant};

use acdc_converters_core::{Converter as _, InlineTextTransform, Options as COpts};
use acdc_converters_html::{Converter, RenderOptions};
use acdc_parser::{Options, SafeMode, ast::DocumentRef, parse};

type Error = Box<dyn std::error::Error>;

fn converter() -> Result<Converter<'static>, Error> {
    Ok(Converter::new(
        COpts::builder().safe_mode(SafeMode::Unsafe).build(),
        Options::builder()
            .with_safe_mode(SafeMode::Unsafe)
            // Keep the non-embedded frame small: link the stylesheet instead of
            // inlining it.
            .with_attribute("linkcss", true),
    )?)
}

/// `<h1>…</h1>` from the header of a full (non-embedded) conversion.
fn h1(html: &str) -> Option<String> {
    let header = html.find("<div id=\"header\">")?;
    let rest = &html[header..];
    let start = rest.find("<h1>")? + 4;
    let end = rest[start..].find("</h1>")? + start;
    Some(rest[start..end].to_string())
}

fn full(conv: &Converter<'static>, doc: DocumentRef<'_>) -> Result<Option<String>, Error> {
    Ok(h1(&conv.convert_to_string(doc, &RenderOptions::default())?))
}

/// Title, plus subtitle if acdc split one off, as plain text.
fn text(doc: DocumentRef<'_>) -> Option<String> {
    let header = doc.header()?;
    let t = InlineTextTransform::default().rendered().decode_char_refs(true);
    let mut s = t.content_to_string(header.title()?);
    if let Some(sub) = header.subtitle() {
        s.push_str(": ");
        s.push_str(&t.content_to_string(sub));
    }
    Some(s)
}

fn title_only(doc: DocumentRef<'_>) -> Option<String> {
    let t = InlineTextTransform::default().rendered().decode_char_refs(true);
    Some(t.content_to_string(doc.header()?.title()?))
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

const SYNTHETIC: &[&str] = &[
    "Using `git` hashes in _Vite_ & *VueJS*",
    "403 -- Permission Denied, sorry!",
    "Back in The Before times...",
    "A 'git up' alias that works for any \"default\" branch",
    "Review: Florence + the Machine Gig, Vancouver 2022",
    "Part one: the start: the end",
    "Links https://example.com[Example] and link:/x/[x] here",
    "See xref:other.adoc[the other page]",
    "With a footnote footnote:[A note.] in it",
    "Attribute {product} in a title",
    "Index ((term)) and (((hidden))) terms",
    "[[anchor]]An anchor",
    "Raw pass:[<b>bold</b>] HTML",
    "#Marked# ^sup^ ~sub~ +plus+ C++",
    "Less < than > and (C) (TM) => arrow",
    "kbd:[Ctrl+C] and icon:heart[] macros",
];

fn main() -> Result<(), Error> {
    let site = std::env::args().nth(1).unwrap_or_else(|| "../refs/content".into());
    let conv = converter()?;

    println!("== synthetic titles: full / mini-equivalent / text");
    for title in SYNTHETIC {
        let src = format!("= {title}\n:product: Asguard\n\nBody.\n");
        let parsed = parse(&src, conv.parser_options())?;
        let doc = parsed.document();
        println!("src  {title}");
        println!("full {}", full(&conv, doc)?.unwrap_or_else(|| "<none>".into()));
        println!("text {}", text(doc).unwrap_or_default());
        println!("ttl  {}", title_only(doc).unwrap_or_default());
        println!();
    }

    // Real pages: migrate `:title:` to `= Title`, as the plan's migration does.
    let mut pages = Vec::new();
    walk(Path::new(&site), &mut pages);
    let (mut n, mut same, mut differ, mut split) = (0, 0, 0, 0);
    let (mut t_embedded, mut t_full, mut t_mini) = (0.0, 0.0, 0.0);
    println!("== real titles where escaped text != full h1");
    for path in &pages {
        let Ok(raw) = fs::read_to_string(path) else { continue };
        let Some(src) = migrate(&raw) else { continue };
        let Ok(parsed) = parse(&src, conv.parser_options()) else { continue };
        let doc = parsed.document();
        let Some(header) = doc.header() else { continue };
        if header.title().is_none() {
            continue;
        }
        n += 1;
        if header.subtitle().is_some() {
            split += 1;
        }

        let started = Instant::now();
        let body = conv.convert_to_string(
            doc,
            &RenderOptions { embedded: true, ..RenderOptions::default() },
        )?;
        t_embedded += started.elapsed().as_secs_f64();
        let started = Instant::now();
        let fh = full(&conv, doc)?.unwrap_or_default();
        t_full += started.elapsed().as_secs_f64();

        // mini: one-line document with the title line and the header's attribute
        // entries.
        let started = Instant::now();
        let mini_src = mini_source(&src);
        let mini = parse(&mini_src, conv.parser_options())?;
        let mh = full(&conv, mini.document())?.unwrap_or_default();
        t_mini += started.elapsed().as_secs_f64();
        std::hint::black_box(&body);

        let th = escape(&text(doc).unwrap_or_default());
        if mh != fh {
            println!("MINI DIFFERS {}\n  full {fh}\n  mini {mh}", path.display());
        }
        if th == fh {
            same += 1;
        } else {
            differ += 1;
            println!("  full {fh}\n  text {th}");
        }
    }
    println!(
        "\n{n} titled pages; text==full for {same}, differs for {differ}; subtitle split off in {split}"
    );
    println!(
        "render time: embedded body {:.0} ms, full page again {:.0} ms, mini doc {:.1} ms",
        t_embedded * 1e3,
        t_full * 1e3,
        t_mini * 1e3
    );
    Ok(())
}

/// The plan's migration for titles: `:title: X` becomes a `= X` line.
fn migrate(raw: &str) -> Option<String> {
    if raw.lines().take(40).any(|l| l.starts_with("= ")) {
        return Some(raw.to_string());
    }
    let line = raw.lines().find(|l| l.starts_with(":title:"))?;
    let title = line[":title:".len()..].trim();
    let rest: String = raw
        .lines()
        .filter(|l| !l.starts_with(":title:"))
        .map(|l| format!("{l}\n"))
        .collect();
    Some(format!("= {title}\n{rest}"))
}

/// The title line and the header's attribute entries.
fn mini_source(src: &str) -> String {
    let mut out = String::new();
    for line in src.lines() {
        if line.trim().is_empty() {
            break;
        }
        if line.starts_with("= ") || line.starts_with(':') {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.path());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "includes" && name != "partials" {
                walk(&path, out);
            }
        } else if name.ends_with(".adoc") && !name.starts_with('_') {
            out.push(path);
        }
    }
}
