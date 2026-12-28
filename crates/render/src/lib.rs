//! Asguard's rendering: acdc block renderers, MiniJinja templates and
//! layouts. See `asguard-plan-v5.md` §3 and §5.

use acdc_converters_core::{
    Converter as _, Diagnostics, Options as ConverterOptions, Warning, WarningSource,
};
use acdc_converters_html::{Converter, RenderOptions};
use acdc_parser::{IncludeLoader, Options, ParseResult, SafeMode};
use asguard_core::{cascade::PageAttributes, config::SiteConfig, parse::parser_options};

/// Errors from building a converter or rendering a page.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// A Page rendered as embedded HTML, with the converter's warnings.
#[derive(Debug)]
pub struct Rendered {
    /// Embedded HTML: no `<html>`, `<head>` or docinfo.
    pub html: String,
    /// Warnings from conversion. Parse warnings are on the `ParseResult`.
    pub warnings: Vec<Warning>,
}

/// The configured HTML converter and the parser options that go with it.
///
/// acdc's `Converter` isn't `Send`, so make one `Processor` per thread. It's
/// cheap to build.
pub struct Processor {
    converter: Converter<'static>,
}

impl Processor {
    /// Configure the converter for `site`. The converter is `Unsafe`, so
    /// inline SVG can come from shared image folders (Indexing validates
    /// image targets instead), and embedded.
    ///
    /// # Errors
    ///
    /// Returns acdc's error when an attribute value is invalid.
    pub fn new(site: &SiteConfig) -> Result<Self, Error> {
        let converter_options = ConverterOptions::builder()
            .safe_mode(SafeMode::Unsafe)
            .embedded(true)
            .build();
        let converter = Converter::new(converter_options, with_highlighting(parser_options(site)))?;
        Ok(Self { converter })
    }

    /// Parser options for one Page: its folder defaults and `page-*`
    /// attributes from the cascade (#8), and its own include loader (the site
    /// include provider, #4), so each Page records its own includes.
    ///
    /// # Errors
    ///
    /// Returns acdc's error when the options can't be rebuilt.
    pub fn page_options(
        &self,
        attributes: &PageAttributes,
        include_loader: IncludeLoader,
    ) -> Result<Options, Error> {
        let options = self.converter.parser_options().clone().into_builder();
        Ok(attributes
            .apply(options)
            .with_include_loader(include_loader)
            .build()?)
    }

    /// Render a parsed Page as embedded HTML.
    ///
    /// # Errors
    ///
    /// Returns acdc's error when the document can't be rendered.
    pub fn render(&self, parsed: &ParseResult) -> Result<Rendered, Error> {
        let options = RenderOptions {
            embedded: true,
            ..RenderOptions::default()
        };
        let source = WarningSource::new("html");
        let mut warnings = Vec::new();
        let mut html = Vec::new();
        let mut diagnostics = Diagnostics::new(&source, &mut warnings);
        self.converter.convert_to_writer(
            parsed.document(),
            &mut html,
            &options,
            &mut diagnostics,
        )?;
        Ok(Rendered {
            html: String::from_utf8(html)?,
            warnings,
        })
    }
}

/// Highlighting defaults, which documents can override. acdc highlights with
/// giallo whatever `source-highlighter` names, and warns for any other name,
/// so the default is `giallo`. Without the feature, no highlighter is named.
/// A value from `site.toml` wins.
fn with_highlighting(mut options: acdc_parser::OptionsBuilder) -> acdc_parser::OptionsBuilder {
    if cfg!(feature = "highlighting") {
        for (name, value) in [("source-highlighter", "giallo"), ("highlight-css", "class")] {
            if options.attribute(name).is_none() {
                options = options.with_default_attribute(name, value);
            }
        }
    }
    options
}
