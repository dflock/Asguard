//! Spike S2: Listing summaries. Compares Pelican's published home-Listing
//! summaries (first 140 words of the content HTML) with the plan's rule:
//! `:description:` (migrated from `:summary:`), then an `[abstract]` block,
//! then the preamble cut at a block boundary.
//!
//!   cargo run --release --bin summaries -- ../refs/content ~/Projects/duncanlock.net/published_output

use std::{collections::BTreeMap, fs, path::Path};

use acdc_converters_core::{Converter as _, Options as COpts, subtree::Subtree};
use acdc_converters_html::{Converter, RenderOptions};
use acdc_parser::{Options, SafeMode, ast::BlockKind, parse_file};

type Error = Box<dyn std::error::Error>;

const BUDGET: usize = 140;

fn words(html: &str) -> usize {
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                text.push(' ');
            }
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    text.split_whitespace().count()
}

/// Slug → (Pelican summary word count, first 80 chars of its text), from every
/// `index*.html` Listing page.
fn pelican(out: &Path) -> BTreeMap<String, (usize, String)> {
    let mut found = BTreeMap::new();
    let Ok(entries) = fs::read_dir(out) else { return found };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("index") && name.ends_with(".html")) {
            continue;
        }
        let Ok(html) = fs::read_to_string(entry.path()) else { continue };
        for article in html.split("<article class=\"index\">").skip(1) {
            let Some(href) = article.split("<h2><a href=\"").nth(1) else { continue };
            let url = &href[..href.find('"').unwrap_or(0)];
            let slug = url.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
            let Some(content) = article.split("<div class=\"article-content\">").nth(1) else {
                continue;
            };
            let summary = content.split("<span class=\"page-item read-more\">").next().unwrap_or("");
            let summary = summary.split("<p class=\"smallprint\">").next().unwrap_or(summary);
            let mut text: String = summary.to_string();
            while let (Some(a), Some(b)) = (text.find('<'), text.find('>')) {
                if b < a {
                    break;
                }
                text.replace_range(a..=b, " ");
            }
            let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
            found.insert(slug, (words(summary), text.chars().take(80).collect()));
        }
    }
    found
}

fn main() -> Result<(), Error> {
    let mut args = std::env::args().skip(1);
    let site = args.next().unwrap_or_else(|| "../refs/content".into());
    let out = args.next().unwrap_or_default();
    let published = pelican(Path::new(&out));
    let conv = Converter::new(
        COpts::builder().safe_mode(SafeMode::Unsafe).embedded(true).build(),
        Options::builder().with_safe_mode(SafeMode::Unsafe),
    )?;
    let embedded = RenderOptions { embedded: true, ..RenderOptions::default() };

    let mut posts = Vec::new();
    walk(&Path::new(&site).join("posts"), &mut posts);
    println!("slug | source | blocks taken/preamble | words: rule / preamble / pelican | flags | pelican starts");
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for path in posts {
        let raw = fs::read_to_string(&path)?;
        if raw.contains(":status: draft") || !raw.contains(":slug:") {
            continue;
        }
        let parsed = parse_file(&path, conv.parser_options())?;
        let doc = parsed.document();
        let slug = doc.attributes().get("slug").and_then(|v| v.text()).unwrap_or_default().to_string();
        let blocks: Vec<_> = doc.blocks().collect();
        let first_section = blocks
            .iter()
            .position(|b| matches!(b.kind(), BlockKind::Section(_)))
            .unwrap_or(blocks.len());
        // Content blocks of the preamble (comments and attribute entries render
        // nothing).
        let preamble: Vec<usize> = (0..first_section)
            .filter(|&i| {
                !matches!(
                    blocks[i].kind(),
                    BlockKind::Comment(_)
                        | BlockKind::DelimitedComment(_)
                        | BlockKind::DocumentAttribute(_)
                )
            })
            .collect();
        let abstract_block = blocks.iter().any(|b| {
            b.metadata().style() == Some("abstract")
        });
        let description = raw.lines().any(|l| l.starts_with(":summary:") || l.starts_with(":description:"));

        let preamble_html = if preamble.is_empty() {
            String::new()
        } else {
            conv.convert_subtree_to_string(doc, Subtree::Blocks(0..first_section), &embedded)?
        };
        // Take whole blocks while the total stays within the budget; always
        // at least one.
        let mut taken = 0;
        let mut rule_words = 0;
        let mut rule_html = String::new();
        for (n, &i) in preamble.iter().enumerate() {
            let html = conv.convert_subtree_to_string(doc, Subtree::Blocks(0..i + 1), &embedded)?;
            let w = words(&html);
            if n > 0 && w > BUDGET {
                break;
            }
            taken = n + 1;
            rule_words = w;
            rule_html = html;
        }
        let source = if description {
            "description"
        } else if abstract_block {
            "abstract"
        } else if preamble.is_empty() {
            "none"
        } else if taken < preamble.len() {
            "preamble, cut"
        } else {
            "preamble, whole"
        };
        *counts.entry(source).or_default() += 1;
        let has_para = preamble[..taken]
            .iter()
            .any(|&i| matches!(blocks[i].kind(), BlockKind::Paragraph(_)));
        let mut flags = Vec::new();
        if !preamble.is_empty() && !has_para {
            flags.push("NO-PARAGRAPH");
            *counts.entry("no paragraph taken").or_default() += 1;
        }
        for (needle, flag) in [
            ("footnote", "FOOTNOTE"),
            (" id=\"", "ID"),
            ("href=\"#", "HASH-LINK"),
            ("<a ", "LINK"),
            ("<img", "IMAGE"),
            ("<pre", "CODE"),
        ] {
            if rule_html.contains(needle) {
                flags.push(flag);
                *counts.entry(flag).or_default() += 1;
            }
        }
        let slug = if slug.is_empty() {
            path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
        } else {
            slug
        };
        let (pw, pstart) = published.get(&slug).cloned().unwrap_or((0, "-".into()));
        println!(
            "{slug} | {source} | {taken}/{} | {rule_words} / {} / {pw} | {flags:?} | {pstart}",
            preamble.len(),
            words(&preamble_html),
        );
    }
    println!("\n{counts:?}");
    Ok(())
}

fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.path());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            walk(&path, out);
        } else if name.ends_with(".adoc") && !name.starts_with('_') {
            out.push(path);
        }
    }
}
