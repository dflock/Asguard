//! Checks the plan's use of acdc's extension API on `fixtures/extensions`:
//! an include provider alongside extensions, a reference normalizer, a site
//! macro with links, a theme wrapper for admonitions, and section rendering.
//!
//!   cargo run --release --bin extensions fixtures/extensions

#[allow(dead_code)]
#[path = "../provider.rs"]
mod provider;
use acdc_converters_core::{
    Converter as _, Diagnostics, Options as COpts, WarningSource,
    pipeline::{Extensions, Pipeline},
    render::{BlockRenderProcessor, BlockRenderer, Next, RenderContext, RenderError},
    subtree::Subtree,
};
use acdc_converters_html::{Converter, RenderOptions};
use acdc_parser::{
    IncludeLoader, Options, ParseResult, SafeMode,
    ast::{BlockKind, BlockRef},
    extensions::{
        BlockBuilder, BlockContext, BlockMacroOutput, BlockMacroProcessor, DocumentEditor,
        Extension, MacroExecutionContext, MacroInvocation, ProcessorError, ReferenceContext,
        Registry,
    },
};
use std::{path::Path, sync::Arc};
// `ParseResult` can be shared between render threads.
const _: () = {
    const fn shared<T: Send + Sync>() {}
    shared::<ParseResult>();
};
#[derive(Clone)]
struct PageList;
impl BlockMacroProcessor for PageList {
    fn process(
        &mut self,
        _: &MacroInvocation<'_>,
        _: &mut MacroExecutionContext,
    ) -> Result<BlockMacroOutput, ProcessorError> {
        Ok(BlockMacroOutput::Deferred)
    }
}
fn links(editor: &mut DocumentEditor<'_>) -> Result<(), ProcessorError> {
    let t: Vec<_> = editor
        .deferred_blocks()
        .map(|d| d.target().clone())
        .collect();
    for t in t {
        editor.replace_placeholder(&t, BlockBuilder::paragraph("x"))?;
        match editor.replace_source(&t, "link:/a/[Page A] +\nxref:b.adoc[Page B]") {
            Ok(()) => println!("replace_source ok"),
            Err(e) => println!("replace_source ERR {e}"),
        }
    }
    Ok(())
}
/// Template wrapper: "before {{default}} after", split on the marker.
struct Template;
impl BlockRenderProcessor for Template {
    fn accepts(&self, _: BlockRef<'_>, _: &mut dyn RenderContext) -> Result<bool, RenderError> {
        Ok(true)
    }
    fn render(&self, _: BlockRef<'_>, mut next: Next<'_, '_>) -> Result<(), RenderError> {
        let (a, b) = "<aside class=\"theme\">\u{0}</aside>\n"
            .split_once('\u{0}')
            .unwrap();
        next.host().write(a.as_bytes())?;
        next.render()?.write(b.as_bytes())
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args()
        .nth(1)
        .ok_or("usage: extensions <site-dir>")?;
    let dir = Path::new(&dir);
    let mut b = Registry::builder();
    b.register(Extension::block_macro("pagelist", PageList))?;
    b.register(Extension::deferred_processor("pagelist", links))?;
    b.register(Extension::reference_normalizer(
        "site",
        |r: &ReferenceContext<'_>| {
            println!(
                "xref {} from {:?}",
                r.target(),
                r.location().file.as_ref().and_then(|f| f.file_name())
            );
            Ok(r.target().strip_prefix("../").map(str::to_owned))
        },
    ))?;
    let includes = provider::SiteIncludes::new(dir)?;
    let options = Options::builder()
        .with_safe_mode(SafeMode::Unsafe)
        .with_attributes([("relfileprefix", "/"), ("relfilesuffix", "/")])
        .with_unknown_block_macro_warnings(true)
        .with_include_loader(IncludeLoader::custom(includes));
    let ext = Extensions::from(b.build()).with_renderer(
        BlockRenderer::new("html", || Template).with_contexts([BlockContext::Admonition]),
    );
    let pipe = Pipeline::new(Converter::new(
        COpts::builder()
            .embedded(true)
            .safe_mode(SafeMode::Unsafe)
            .build(),
        options,
    )?)
    .with_extensions(ext);
    let doc = Arc::new(pipe.parse_file(dir.join("main.adoc"))?);
    for w in doc.warnings() {
        println!("WARN {w}");
    }
    let src = WarningSource::new("html");
    let mut ws = Vec::new();
    let mut out = Vec::new();
    pipe.write_to(
        doc.document(),
        &mut out,
        None,
        None,
        &mut Diagnostics::new(&src, &mut ws),
    )?;
    println!("{}", String::from_utf8(out)?);
    for block in doc.document().blocks() {
        if let BlockKind::Section(s) = block.kind() {
            println!(
                "--- CHUNK\n{}",
                pipe.converter().convert_subtree_to_string(
                    doc.document(),
                    Subtree::Section(s),
                    &RenderOptions::default()
                )?
            );
        }
    }
    Ok(())
}
