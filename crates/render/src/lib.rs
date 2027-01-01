//! Asguard's rendering: acdc block renderers, MiniJinja templates and
//! layouts. See `asguard-plan-v5.md` §3 and §5.

use acdc_converters_core::document_attribute_text;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    sync::Arc,
};

use acdc_converters_core::{
    Converter as _, Diagnostics, Options as ConverterOptions, Warning, WarningSource,
    xref::ReferenceResolution,
};
use acdc_converters_html::{Converter, HtmlVariant, RenderOptions};
use acdc_parser::{AttributeValue, IncludeLoader, Options, ParseResult, SafeMode};
use asguard_core::{
    cascade::PageAttributes,
    config::{self, SiteConfig},
    parse::parser_options,
    xrefs::Links,
};

pub mod build;
pub mod filters;
pub mod layouts;

/// The file the highlight CSS is written to, at the top of the Output Folder.
pub const HIGHLIGHT_CSS: &str = "acdc-highlight.css";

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
        Self::build(site, None)
    }

    /// Like [`Processor::new`], with xrefs resolved to the URLs of the Pages
    /// in `links` (#14). Render with [`Processor::render_page`], so the
    /// resolver knows which Page an xref is in.
    ///
    /// # Errors
    ///
    /// Returns acdc's error when an attribute value is invalid.
    pub fn with_links(site: &SiteConfig, links: Arc<Links>) -> Result<Self, Error> {
        Self::build(site, Some(links))
    }

    fn build(site: &SiteConfig, links: Option<Arc<Links>>) -> Result<Self, Error> {
        let mut converter_options = ConverterOptions::builder()
            .safe_mode(SafeMode::Unsafe)
            .embedded(true);
        if let Some(links) = links {
            converter_options = converter_options.reference_resolver(move |xref| {
                let chain = xref.location().start().include_chain();
                let resolved = CURRENT_PAGE.with_borrow(|page| {
                    links.resolve(
                        page,
                        chain.into_iter().flatten(),
                        xref.target(),
                        xref.target_is_local(),
                    )
                })?;
                Some(ReferenceResolution {
                    url: Some(resolved.url),
                    text: resolved.text,
                })
            });
        }
        let converter_options = converter_options.build();
        let converter = Converter::new(converter_options, with_highlighting(parser_options(site)))?;
        let converter = match site.html_variant {
            config::HtmlVariant::Standard => converter,
            config::HtmlVariant::Semantic => converter.with_variant(HtmlVariant::Semantic)?,
        };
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

    /// Render the Page `source`, a path in the Content Folder, as embedded
    /// HTML. Its xrefs resolve from `source` when the processor has links.
    ///
    /// # Errors
    ///
    /// Returns acdc's error when the document can't be rendered.
    ///
    /// `folder` is the Page's folder, which acdc reads `opts=inline` SVGs
    /// from.
    pub fn render_page(
        &self,
        parsed: &ParseResult,
        source: &Path,
        folder: &Path,
    ) -> Result<Rendered, Error> {
        CURRENT_PAGE.with_borrow_mut(|page| source.clone_into(page));
        let rendered = self.render_with(parsed, Some(folder));
        CURRENT_PAGE.with_borrow_mut(PathBuf::clear);
        rendered
    }

    /// Render a parsed Page as embedded HTML.
    ///
    /// # Errors
    ///
    /// Returns acdc's error when the document can't be rendered.
    pub fn render(&self, parsed: &ParseResult) -> Result<Rendered, Error> {
        self.render_with(parsed, None)
    }

    fn render_with(&self, parsed: &ParseResult, folder: Option<&Path>) -> Result<Rendered, Error> {
        let options = RenderOptions {
            embedded: true,
            source_dir: folder.map(Path::to_owned),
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

thread_local! {
    /// The Page being rendered on this thread, for the xref resolver: acdc
    /// sets the resolver once per converter and doesn't say which document
    /// it's converting. Building a converter per Page is the alternative.
    static CURRENT_PAGE: RefCell<PathBuf> = const { RefCell::new(PathBuf::new()) };
}

/// The site's CSS for highlighted source blocks, when `highlight-css` is
/// `class`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightCss {
    /// The stylesheet.
    pub css: String,
    /// The `highlight-style` it was made for, when set. The class names
    /// differ between styles, so a Page with another style gets wrong colours.
    pub style: Option<String>,
}

impl Processor {
    /// The stylesheet for class-based highlighting, from the site's
    /// attributes (`site.toml` and the Profiles), or `None` when there's no
    /// highlighting or `highlight-css` isn't `class`.
    ///
    /// acdc doesn't offer the CSS on its own, so this converts an empty
    /// standalone document without the default stylesheet and takes the one
    /// `<style>` block from its head.
    ///
    /// # Errors
    ///
    /// Returns acdc's error when the document can't be parsed or converted.
    pub fn highlight_css(&self) -> Result<Option<HighlightCss>, Error> {
        let builder = self
            .converter
            .parser_options()
            .clone()
            .into_builder()
            .with_attribute("stylesheet", AttributeValue::Bool(false))
            .with_attribute("webfonts", AttributeValue::Bool(false));
        let options = builder.clone().build()?;
        let parsed = acdc_parser::parse("= Highlight\n", &options)?;
        let attributes = parsed.document().attributes();
        let text = |name| document_attribute_text(attributes.get(name)).map(str::trim);
        if !cfg!(feature = "highlighting")
            || text("source-highlighter").is_none_or(|value| value.is_empty() || value == "none")
            || text("highlight-css") != Some("class")
        {
            return Ok(None);
        }
        let style = text("highlight-style")
            .filter(|style| !style.is_empty())
            .map(str::to_owned);
        let standalone = Converter::new(
            ConverterOptions::builder()
                .safe_mode(SafeMode::Unsafe)
                .embedded(false)
                .build(),
            builder,
        )?;
        let source = WarningSource::new("html");
        let mut warnings = Vec::new();
        let mut html = Vec::new();
        standalone.convert_to_writer(
            parsed.document(),
            &mut html,
            &RenderOptions::default(),
            &mut Diagnostics::new(&source, &mut warnings),
        )?;
        let html = String::from_utf8(html)?;
        let mut blocks = html.split("<style>\n").skip(1);
        let (Some(block), None) = (blocks.next(), blocks.next()) else {
            return Err("acdc's standalone HTML didn't have exactly one <style> block".into());
        };
        let Some((css, _)) = block.split_once("</style>") else {
            return Err("acdc's <style> block wasn't closed".into());
        };
        Ok(Some(HighlightCss {
            css: css.to_owned(),
            style,
        }))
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
