//! Asguard's rendering: acdc block renderers, MiniJinja templates and
//! layouts. See `asguard-plan-v5.md` §3 and §5.

use acdc_converters_core::{Converter as _, Options as ConverterOptions};
use acdc_converters_html::{Converter, RenderOptions};
use acdc_parser::{Options, ParseResult};

/// Errors from building a converter or rendering a page.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// Render a parsed document as embedded HTML (no `<html>` or `<head>`).
/// Placeholder until #9.
///
/// # Errors
///
/// Returns acdc's error when the converter can't be built or the document
/// can't be rendered.
pub fn render_embedded(parsed: &ParseResult) -> Result<String, Error> {
    let converter = Converter::new(
        ConverterOptions::builder().embedded(true).build(),
        Options::builder(),
    )?;
    let options = RenderOptions {
        embedded: true,
        ..RenderOptions::default()
    };
    Ok(converter.convert_to_string(parsed.document(), &options)?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn renders_a_paragraph() {
        let parsed = asguard_core::parse_str("= Hello\n\nA paragraph.\n").expect("parse");
        let html = super::render_embedded(&parsed).expect("render");
        assert!(html.contains("<p>A paragraph.</p>"), "{html}");
        assert!(!html.contains("<html"), "{html}");
    }
}
