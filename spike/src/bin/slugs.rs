//! Spike S3: Pelican-compatible slugs in Rust.
//!
//! Reads one value per line on stdin and prints its slug, computed the way
//! Pelican 4.11's `slugify` does with the default `SLUG_REGEX_SUBSTITUTIONS`:
//! strip tags and unescape (MarkupSafe `striptags`), NFKC, transliterate
//! (`unidecode` there, `deunicode` here), the four regex substitutions, lower
//! case, strip.
//!
//!   cargo run --release --bin slugs < values.txt

use std::io::{self, BufRead, Write};

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

/// Python's `str.isspace()`, which `split()` and `strip()` use: Unicode
/// whitespace plus the ASCII separators U+001C–U+001F.
fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// MarkupSafe's `striptags`: remove comments, then tags, collapse whitespace,
/// then unescape HTML entities.
fn striptags(value: &str) -> String {
    let mut s = value.to_string();
    while let Some(start) = s.find("<!--") {
        match s[start..].find("-->") {
            Some(end) => s.replace_range(start..start + end + 3, ""),
            None => break,
        }
    }
    while let Some(start) = s.find('<') {
        match s[start..].find('>') {
            Some(end) => s.replace_range(start..=start + end, ""),
            None => break,
        }
    }
    let collapsed = s.split(py_space).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    html_escape::decode_html_entities(&collapsed).into_owned()
}

pub struct Slugger {
    not_word: Regex,
    dashes: Regex,
}

impl Slugger {
    pub fn new() -> Self {
        Self {
            // `[^\w\s-]`; the input is ASCII by now, so Unicode classes match
            // Python's.
            not_word: Regex::new(r"[^\w\s\x1c-\x1f-]").unwrap(),
            dashes: Regex::new(r"[-\s\x1c-\x1f]+").unwrap(),
        }
    }

    pub fn slug(&self, value: &str) -> String {
        let value = striptags(value);
        let value: String = value.nfkc().collect();
        // unidecode drops characters it has no mapping for; deunicode's
        // default inserts "[?]". SLUG_TRANSLIT=unidecode|any_ascii tries the
        // other Rust crates.
        let value = match std::env::var("SLUG_TRANSLIT").as_deref() {
            Ok("unidecode") => unidecode::unidecode(&value),
            Ok("any_ascii") => any_ascii::any_ascii(&value),
            _ => deunicode::deunicode_with_tofu(&value, ""),
        };
        let value = self.not_word.replace_all(&value, "");
        let value = value.trim_matches(py_space);
        let value = self.dashes.replace_all(value, "-");
        value.to_lowercase().trim_matches(py_space).to_string()
    }
}

fn main() {
    let slugger = Slugger::new();
    let stdin = io::stdin();
    let mut out = io::BufWriter::new(io::stdout());
    let mode = std::env::var("SLUG_CRATE").unwrap_or_default();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let slug = match mode.as_str() {
            // Off-the-shelf crates, for comparison.
            "slug" => slug::slugify(&line),
            "slugify-rs" => {
                use slugify_rs::slugify;
                slugify!(&line)
            }
            _ => slugger.slug(&line),
        };
        writeln!(out, "{slug}").unwrap();
    }
}
