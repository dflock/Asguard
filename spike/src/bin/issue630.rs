//! Does acdc #649 fix #630? Runs #630's example with a resolver.
use acdc_converters_core::{Converter as _, Diagnostics, Options as COpts, WarningSource, xref::ReferenceResolution};
use acdc_converters_html::{Converter, RenderOptions};
use acdc_parser::{Options, parse};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let src = "= Home\n\nSee xref:guide/install.adoc#prereqs[].\n\nAs shown in <<knuth84>>.\n\nExplicit xref:guide/install.adoc#prereqs[My text].\n\nEscaping <<esc>>.\n";
    let popts = Options::builder()
        .with_attribute("relfileprefix", "/")
        .with_attribute("relfilesuffix", "/");
    for with_resolver in [false, true] {
        let mut copts = COpts::builder().embedded(true);
        if with_resolver {
            copts = copts.reference_resolver(|xref| {
                let loc = xref.location().start();
                eprintln!("  resolver: target={:?} local={} line={} col={}", xref.target(), xref.target_is_local(), loc.line(), loc.column());
                match xref.target() {
                    "guide/install.adoc#prereqs" => Some(ReferenceResolution { url: None, text: Some("Prerequisites".into()) }),
                    "knuth84" => Some(ReferenceResolution { url: Some("/references/#knuth84".into()), text: Some("[Knuth84]".into()) }),
                    "esc" => Some(ReferenceResolution { url: Some("/a?b=1&c=\"2\"".into()), text: Some("<b>x</b> & y".into()) }),
                    _ => None,
                }
            });
        }
        let conv = Converter::new(copts.build(), popts.clone())?;
        let parsed = parse(src, conv.parser_options())?;
        println!("== resolver: {with_resolver}");
        for w in parsed.warnings() {
            println!("parser warning: {:?} / {w}", w.kind);
        }
        let mut out = Vec::new();
        let mut warnings = Vec::new();
        let source = WarningSource::new("html");
        conv.convert_to_writer(parsed.document(), &mut out, &RenderOptions { embedded: true, ..RenderOptions::default() }, &mut Diagnostics::new(&source, &mut warnings))?;
        for w in &warnings {
            println!("converter warning: {w}");
        }
        for line in String::from_utf8(out)?.lines().filter(|l| l.starts_with("<p>")) {
            println!("{line}");
        }
    }
    Ok(())
}
