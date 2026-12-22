//! Spike S4: Word Count from a Document. Walks each post's AST, collects the
//! text a reader reads, and compares three ways of counting it with the old
//! `stats.csv` (`wc -w` on the source, minus attribute, image and video lines).
//!
//!   cargo run --release --bin wordcount -- ../refs/content [--text <post.adoc>]
//!
//! What counts: the document title and subtitle, section and discrete-heading
//! titles, block titles (captions), paragraphs, list items, description-list
//! terms and definitions, table cells, admonitions, quotes and verses with
//! their attribution and citation, and footnote definitions.
//!
//! What doesn't: listing, source, literal, passthrough, comment and STEM
//! blocks, attribute entries, image alt text, footnote and callout markers,
//! anchors, concealed index terms, raw passthrough inlines and inline STEM.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

use acdc_converters_core::InlineTextTransform;
use acdc_parser::{
    FormatKind, Options, SafeMode,
    ast::{BlockKind, ContentRef, DocumentRef, InlineKind, InlineRef, StructuralRef},
    parse_file,
};
use unicode_segmentation::UnicodeSegmentation;

type Error = Box<dyn std::error::Error>;

/// Words inside inline monospace and literal spans, which the count includes.
static INLINE_CODE: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct Text {
    out: String,
    /// Words by where they came from, for the breakdown.
    parts: BTreeMap<&'static str, usize>,
}

impl Text {
    fn add(&mut self, doc: DocumentRef<'_>, part: &'static str, content: Option<ContentRef<'_>>) {
        let Some(content) = content else { return };
        let mut s = String::new();
        inlines(doc, &mut s, content);
        *self.parts.entry(part).or_default() += words(&s);
        self.out.push_str(&s);
        self.out.push('\n');
    }
}

/// Inline text a reader sees in the prose. Footnote markers, callout numbers,
/// anchors, images, raw passthroughs and STEM are skipped; formatted spans
/// recurse; everything else uses acdc's rendered plain text.
fn inlines(doc: DocumentRef<'_>, out: &mut String, content: ContentRef<'_>) {
    let t = InlineTextTransform::default()
        .rendered()
        .decode_char_refs(true)
        .line_break(" ")
        .references(doc.references());
    for node in content.inlines() {
        match node.kind() {
            InlineKind::Footnote(_)
            | InlineKind::Callout(_)
            | InlineKind::Anchor(_)
            | InlineKind::Image(_)
            | InlineKind::Icon(_)
            | InlineKind::Stem(_) => out.push(' '),
            InlineKind::IndexTerm(term) if !term.is_visible() => {}
            // `+++…+++` and `pass:[…]`: raw output, not prose.
            InlineKind::Raw(raw) if raw.text_part().substitutions().next().is_none() => out.push(' '),
            InlineKind::Formatted(span) => {
                if span.kind() == FormatKind::Monospace {
                    let mut code = String::new();
                    inlines(doc, &mut code, span.content());
                    INLINE_CODE.fetch_add(whitespace_alnum(&code), Ordering::Relaxed);
                    out.push_str(&code);
                } else {
                    inlines(doc, out, span.content());
                }
            }
            _ => {
                let _ = t.write_inlines(out, std::iter::once::<InlineRef<'_>>(node));
            }
        }
    }
}

fn collect(doc: DocumentRef<'_>) -> Text {
    let mut text = Text::default();
    if let Some(header) = doc.header() {
        text.add(doc, "titles", header.title());
        text.add(doc, "titles", header.subtitle());
    }
    for node in doc.descendants() {
        match node {
            StructuralRef::Block(block) => {
                match block.kind() {
                    BlockKind::Section(s) => text.add(doc, "titles", s.title()),
                    BlockKind::DiscreteHeading(h) => text.add(doc, "titles", h.title()),
                    _ => text.add(doc, "captions", block.metadata().title()),
                }
                match block.kind() {
                    BlockKind::Paragraph(p) => text.add(doc, "paragraphs", Some(p.content())),
                    BlockKind::DelimitedVerse(v) => {
                        text.add(doc, "quotes", Some(v.content()));
                        text.add(doc, "quotes", v.attribution());
                        text.add(doc, "quotes", v.citetitle());
                    }
                    BlockKind::DelimitedQuote(q) => {
                        text.add(doc, "quotes", q.attribution());
                        text.add(doc, "quotes", q.citetitle());
                    }
                    _ => {}
                }
            }
            StructuralRef::ListItem(item) => text.add(doc, "lists", Some(item.principal())),
            StructuralRef::DescriptionListTerm(term) => text.add(doc, "lists", Some(term.content())),
            StructuralRef::DescriptionListDefinition(def) => text.add(doc, "lists", def.principal()),
            StructuralRef::TableCell(cell) => {
                for f in cell.footnotes() {
                    text.add(doc, "footnotes", Some(f.content()));
                }
            }
            _ => {}
        }
    }
    for f in doc.footnotes() {
        text.add(doc, "footnotes", Some(f.content()));
    }
    text
}

fn words(s: &str) -> usize {
    whitespace_alnum(s)
}

/// Whitespace-separated tokens with at least one letter or digit.
fn whitespace_alnum(s: &str) -> usize {
    s.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
}

fn by_slug(dir: &Path, slug: &str) -> Option<std::path::PathBuf> {
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = by_slug(&path, slug) {
                return Some(found);
            }
        } else if fs::read_to_string(&path).is_ok_and(|s| s.lines().any(|l| l == format!(":slug: {slug}") || l.starts_with(&format!(":slug: {slug}-")))) {
            return Some(path);
        }
    }
    None
}

fn main() -> Result<(), Error> {
    let mut args = std::env::args().skip(1);
    let site = args.next().unwrap_or_else(|| "../refs/content".into());
    let site = Path::new(&site).canonicalize()?;
    let options = Options::builder().with_safe_mode(SafeMode::Unsafe).build()?;

    if args.next().as_deref() == Some("--text") {
        let path = args.next().ok_or("--text needs a path")?;
        let parsed = parse_file(&path, &options)?;
        let text = collect(parsed.document());
        print!("{}", text.out);
        eprintln!("{:?}", text.parts);
        return Ok(());
    }

    let csv = fs::read_to_string(site.join("stats/stats.csv"))?;
    let mut rows = Vec::new();
    for line in csv.lines().skip(1) {
        // "./cat/file.adoc",wc,date,"slug",status
        let file = line.split('"').nth(1).unwrap_or_default().to_string();
        let wc: usize = line.split('"').nth(2).and_then(|r| r.split(',').nth(1)).and_then(|n| n.parse().ok()).unwrap_or(0);
        let status = line.rsplit(',').next().unwrap_or_default().to_string();
        let slug = line.split('"').nth(3).unwrap_or_default().to_string();
        rows.push((file, wc, status, slug));
    }

    let mut report = String::new();
    writeln!(report, "file\tstatus\tstats.csv\twhitespace\twhitespace_alnum\tunicode_words\tbreakdown")?;
    let (mut old_total, mut new_total) = (0, 0);
    for (file, old, status, slug) in &rows {
        let mut path = site.join("posts").join(file.trim_start_matches("./"));
        // stats.csv predates some renames: find the post by its slug, or a slug
        // that extends it (the thanks posts gained a handle suffix).
        if !path.exists() {
            if let Some(found) = by_slug(&site.join("posts"), slug) {
                path = found;
            }
        }
        let parsed = match parse_file(&path, &options) {
            Ok(p) => p,
            Err(e) => {
                writeln!(report, "{file}\tERROR {e}")?;
                continue;
            }
        };
        let code_before = INLINE_CODE.load(Ordering::Relaxed);
        let text = collect(parsed.document());
        let ws = text.out.split_whitespace().count();
        let wa = whitespace_alnum(&text.out);
        let uw = text.out.unicode_words().count();
        if status == "published" {
            old_total += old;
            new_total += wa;
        } else {
            INLINE_CODE.store(code_before, Ordering::Relaxed);
        }
        let parts: Vec<String> = text.parts.iter().map(|(k, v)| format!("{k}={v}")).collect();
        writeln!(report, "{file}\t{status}\t{old}\t{ws}\t{wa}\t{uw}\t{}", parts.join(" "))?;
    }
    print!("{report}");
    eprintln!(
        "published totals: stats.csv {old_total}, whitespace_alnum {new_total}, of which inline monospace {}",
        INLINE_CODE.load(Ordering::Relaxed)
    );
    Ok(())
}
