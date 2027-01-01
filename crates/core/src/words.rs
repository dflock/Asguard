//! Word Count and reading time (#18, spike S4 in `spike/RESULTS.md` §18).
//!
//! Word Count is the words a reader reads on a Page, after includes and
//! conditionals:
//!
//! - **Counted:** the document title and subtitle, section and
//!   discrete-heading titles, every other block's title (captions),
//!   paragraphs (which covers table cells, admonitions and example, sidebar,
//!   open and quote bodies), list items, description-list terms and
//!   definitions, verse content, quote and verse attribution and citation,
//!   and footnote definitions, once each. Inline monospace counts, as part
//!   of its sentence.
//! - **Not counted:** listing, source, literal, passthrough, comment and STEM
//!   blocks, which the walk never enters; attribute entries and the author
//!   and revision lines; image alt text; footnote and callout markers,
//!   anchors, inline images and icons, concealed index terms, inline STEM and
//!   raw passthroughs; generated caption prefixes and admonition labels.
//!
//! A word is a whitespace-separated token with at least one letter or digit.
//!
//! Indexing counts before the Site Model is complete, so an xref with no
//! text counts acdc's fallback text, not the target's title that the Page
//! shows.

use std::num::NonZeroU32;

use acdc_converters_core::InlineTextTransform;
use acdc_parser::ast::{BlockKind, ContentRef, DocumentRef, InlineKind, StructuralRef};

/// The Word Count of `doc`.
#[must_use]
pub fn word_count(doc: DocumentRef<'_>) -> usize {
    let mut counter = Counter {
        transform: InlineTextTransform::default()
            .rendered()
            .decode_char_refs(true)
            .line_break(" ")
            .references(doc.references()),
        text: String::new(),
        words: 0,
    };
    if let Some(header) = doc.header() {
        counter.add(header.title());
        counter.add(header.subtitle());
    }
    for node in doc.descendants() {
        match node {
            StructuralRef::Block(block) => {
                match block.kind() {
                    BlockKind::Section(section) => counter.add(section.title()),
                    BlockKind::DiscreteHeading(heading) => counter.add(heading.title()),
                    _ => counter.add(block.metadata().title()),
                }
                match block.kind() {
                    BlockKind::Paragraph(paragraph) => counter.add(Some(paragraph.content())),
                    BlockKind::DelimitedVerse(verse) => {
                        counter.add(Some(verse.content()));
                        counter.add(verse.attribution());
                        counter.add(verse.citetitle());
                    }
                    BlockKind::DelimitedQuote(quote) => {
                        counter.add(quote.attribution());
                        counter.add(quote.citetitle());
                    }
                    _ => {}
                }
            }
            StructuralRef::ListItem(item) => counter.add(Some(item.principal())),
            StructuralRef::DescriptionListTerm(term) => counter.add(Some(term.content())),
            StructuralRef::DescriptionListDefinition(definition) => {
                counter.add(definition.principal());
            }
            StructuralRef::TableCell(cell) => {
                for footnote in cell.footnotes() {
                    counter.add(Some(footnote.content()));
                }
            }
            _ => {}
        }
    }
    for footnote in doc.footnotes() {
        counter.add(Some(footnote.content()));
    }
    counter.words
}

/// Minutes to read `word_count` words at `words_per_minute`, rounded up:
/// at least 1 when there are any words, as Pelican's `post_stats`.
#[must_use]
pub fn reading_minutes(word_count: usize, words_per_minute: NonZeroU32) -> usize {
    word_count.div_ceil(words_per_minute.get() as usize)
}

/// Tokens in `text` that have a letter or digit.
#[must_use]
pub fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count()
}

struct Counter<'doc> {
    transform: InlineTextTransform<'static, 'doc>,
    /// Reused for each piece of content.
    text: String,
    words: usize,
}

impl Counter<'_> {
    fn add(&mut self, content: Option<ContentRef<'_>>) {
        let Some(content) = content else { return };
        self.text.clear();
        let mut text = std::mem::take(&mut self.text);
        self.inlines(&mut text, content);
        self.words += count_words(&text);
        self.text = text;
    }

    /// The text a reader sees in `content`. Markers, anchors, images, raw
    /// passthroughs and STEM become a space; formatted spans recurse; the
    /// rest is acdc's rendered plain text.
    fn inlines(&self, out: &mut String, content: ContentRef<'_>) {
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
                InlineKind::Raw(raw) if raw.text_part().substitutions().next().is_none() => {
                    out.push(' ');
                }
                InlineKind::Formatted(span) => self.inlines(out, span.content()),
                _ => {
                    let _ = self.transform.write_inlines(out, std::iter::once(node));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_has_a_letter_or_digit() {
        assert_eq!(count_words("Hello — world … & 42 x-y"), 4);
        assert_eq!(count_words("  "), 0);
    }

    #[test]
    fn reading_time_rounds_up() {
        let rate = NonZeroU32::new(250).unwrap();
        assert_eq!(reading_minutes(0, rate), 0);
        assert_eq!(reading_minutes(1, rate), 1);
        assert_eq!(reading_minutes(250, rate), 1);
        assert_eq!(reading_minutes(251, rate), 2);
    }
}
