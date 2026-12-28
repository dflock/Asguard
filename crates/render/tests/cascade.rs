//! Issue #8: entries in `_attributes.adoc` render as they would in the header,
//! except a literal `<`, `>` or `&` outside a URL, which gets a warning.

use std::{fs, path::Path};

use acdc_parser::{IncludeLoader, parse};
use asguard_core::{
    cascade::{Cascade, PageAttributes},
    config,
};
use asguard_render::Processor;

const ENTRIES: &str = "\
:raw: pass:[<b>raw</b>]
:url-x: https://example.test/?a=1&b=2
";
const BODY: &str = "{raw} {url-x}[link] {url-x}\n";

#[test]
fn folder_entries_render_like_header_entries() {
    let site = Path::new(env!("CARGO_TARGET_TMPDIR")).join("render-cascade");
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(site.join("content")).unwrap();
    fs::write(site.join("site.toml"), "title = \"S\"\n").unwrap();
    fs::write(site.join("content/_attributes.adoc"), ENTRIES).unwrap();
    let config = config::load(&site, &[]).unwrap();
    let processor = Processor::new(&config).unwrap();
    let render = |source: &str, attributes: &PageAttributes| {
        let options = processor
            .page_options(attributes, IncludeLoader::Disabled)
            .unwrap();
        processor
            .render(&parse(source, &options).unwrap())
            .unwrap()
            .html
    };

    let cascade = Cascade::new(&config, &site).unwrap();
    let folder = cascade.page(&site.join("content/a.adoc"));
    let from_folder = render(&format!("= T\n\n{BODY}"), &folder);
    let from_header = render(
        &format!("= T\n{ENTRIES}\n{BODY}"),
        &PageAttributes::default(),
    );
    assert!(cascade.take_diagnostics().is_empty());
    assert_eq!(from_folder, from_header);
    assert!(
        from_folder.contains("<b>raw</b> <a href=\"https://example.test/?a=1&amp;b=2\">link</a>"),
        "{from_folder}"
    );

    fs::write(
        site.join("content/_attributes.adoc"),
        ":lt: a < b\n:amp: Fish & Chips\n:ok: Fish &amp; Chips\n",
    )
    .unwrap();
    let cascade = Cascade::new(&config, &site).unwrap();
    let folder = cascade.page(&site.join("content/a.adoc"));
    let mut warnings: Vec<_> = cascade
        .take_diagnostics()
        .into_iter()
        .map(|d| (d.code, d.place.and_then(|place| place.line)))
        .collect();
    warnings.sort();
    assert_eq!(
        warnings,
        [
            ("folder-attribute-markup".to_owned(), Some(1)),
            ("folder-attribute-markup".to_owned(), Some(2)),
        ]
    );
    let html = render("{ok}\n", &folder);
    assert!(html.contains("<p>Fish &amp; Chips</p>"), "{html}");
}
