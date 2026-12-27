//! Asguard's core: the Site Model, the site include provider and the build
//! pipeline. See `asguard-plan-v5.md` §3.

pub use acdc_parser;

pub mod config;

/// Parse one AsciiDoc document from a string, with Asguard's fixed parser
/// settings that don't depend on a site. Placeholder until #3.
///
/// # Errors
///
/// Returns acdc's error when the options can't be built or the source can't
/// be parsed.
pub fn parse_str(source: &str) -> Result<acdc_parser::ParseResult, acdc_parser::Error> {
    let options = acdc_parser::Options::builder()
        .with_compatibility_mode(acdc_parser::CompatibilityMode::Asciidoctor)
        .build()?;
    acdc_parser::parse(source, &options)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_a_titled_document() {
        let parsed = super::parse_str("= Hello\n\nA paragraph.\n").expect("parse");
        let title = parsed
            .document()
            .header()
            .and_then(acdc_parser::ast::HeaderRef::title);
        assert!(title.is_some());
    }
}
