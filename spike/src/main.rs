//! Asguard phase 0 spike.
//!
//! Subcommands:
//!   readiness <site-dir>                   parse and render every page, report problems
//!   sandbox <site-dir> <page>              show include records for one page
//!   make-corpus <site-dir> <out-dir> <n>   copy the site's text files n times
//!   scale <corpus-dir> [--no-render]       parallel parse (keeping ASTs) and render

mod provider;

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

use acdc_converters_core::{Converter, Options as ConverterOptions};
use acdc_converters_html::{HtmlVariant, Converter as HtmlConverter, RenderOptions};
use acdc_parser::{IncludeLoader, Options, ParseResult, SafeMode, parse_file};
use rayon::prelude::*;

use crate::provider::{Outcome, SiteIncludes};

// Phase 0 check: can a parsed document move between threads? This fails to
// compile if `ParseResult` is not `Send`.
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<ParseResult>();
};

type Error = Box<dyn std::error::Error>;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["readiness", site] => readiness(Path::new(site)),
        ["sandbox", site, page] => sandbox(Path::new(site), Path::new(page)),
        ["make-corpus", site, out, n] => make_corpus(Path::new(site), Path::new(out), n.parse().unwrap_or(10)),
        ["scale", corpus] => scale(Path::new(corpus), true),
        ["scale", corpus, "--no-render"] => scale(Path::new(corpus), false),
        _ => {
            eprintln!("usage: see the module documentation in src/main.rs");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

/// Every `.adoc` file that would become a page: not under `includes/` or
/// `partials/`, and not starting with `_`.
fn discover_pages(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "includes" && name != "partials" {
                    walk(&path, out);
                }
            } else if name.ends_with(".adoc") && !name.starts_with('_') {
                out.push(path);
            }
        }
    }
    let mut pages = Vec::new();
    walk(root, &mut pages);
    pages.sort();
    pages
}

/// The HTML processor, configured the way the plan's section 2 describes.
fn make_processor() -> Result<HtmlConverter<'static>, Error> {
    let converter_options = ConverterOptions::builder()
        .embedded(true)
        .safe_mode(SafeMode::Unsafe)
        .build();
    // ASGUARD_SPIKE_NO_HIGHLIGHT=1 turns highlighting off, to measure its cost.
    // acdc highlights whenever `source-highlighter` has any value, so the
    // attribute is left out entirely to turn highlighting off.
    let mut attributes = vec![("env", "site"), ("site-gen", "asguard")];
    if env::var_os("ASGUARD_SPIKE_NO_HIGHLIGHT").is_none() {
        attributes.push(("source-highlighter", "syntect"));
    }
    let parser_options = Options::builder()
        .with_safe_mode(SafeMode::Unsafe)
        .with_attributes(attributes)
        .with_attribute("env-site", true)
        .with_attribute("site-gen-asguard", true)
        .with_attribute("experimental", true);
    // ASGUARD_SPIKE_EXTENSIONS=1 registers a no-op reference normalizer, to
    // measure what any extension registry costs (acdc's compact storage is
    // only used for parses without extensions).
    // ASGUARD_SPIKE_EXTENSIONS=empty registers a registry with nothing in it.
    let parser_options = if env::var("ASGUARD_SPIKE_EXTENSIONS").as_deref() == Ok("empty") {
        parser_options.with_extension_registry(acdc_parser::extensions::Registry::builder().build())
    } else if env::var_os("ASGUARD_SPIKE_EXTENSIONS").is_some() {
        let mut registry = acdc_parser::extensions::Registry::builder();
        registry
            .register(acdc_parser::extensions::Extension::reference_normalizer(
                "noop",
                |_: &acdc_parser::extensions::ReferenceContext<'_>| Ok(None),
            ))
            .map_err(|e| Error::from(e.to_string()))?;
        parser_options.with_extension_registry(registry.build())
    } else {
        parser_options
    };
    Ok(HtmlConverter::new_with_variant(
        converter_options,
        parser_options,
        HtmlVariant::Standard,
    )?)
}

/// Per-page parser options: the processor's options plus a fresh include
/// provider, so each page gets its own include records.
fn page_options(
    processor: &HtmlConverter<'static>,
    includes: &SiteIncludes,
) -> Result<Options, Error> {
    Ok(processor
        .parser_options()
        .clone()
        .into_builder()
        .with_include_loader(IncludeLoader::custom(includes.clone()))
        .build()?)
}

fn render(processor: &HtmlConverter<'static>, parsed: &ParseResult) -> Result<String, Error> {
    let options = RenderOptions {
        embedded: true,
        ..RenderOptions::default()
    };
    Ok(processor.convert_to_string(parsed.document(), &options)?)
}

/// The interim "SSG lint pass" for undefined attribute references (P5):
/// literal `{name}` left in rendered HTML, outside `<pre>` and `<code>`.
fn unresolved_references(html: &str) -> Vec<String> {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find(['<']) {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        let skip = ["<pre", "<code"]
            .iter()
            .find(|tag| rest.starts_with(**tag))
            .map(|tag| if *tag == "<pre" { "</pre>" } else { "</code>" });
        if let Some(close) = skip {
            match rest.find(close) {
                Some(end) => rest = &rest[end + close.len()..],
                None => rest = "",
            }
        } else {
            // Keep attribute values (such as src="{static}/x.png") in the scan.
            let end = rest.find('>').map_or(rest.len(), |i| i + 1);
            text.push_str(&rest[..end]);
            rest = &rest[end..];
        }
    }
    text.push_str(rest);

    let mut found = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let name_len = bytes[i + 1..]
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b == b'-')
                .count();
            if name_len > 0 && bytes.get(i + 1 + name_len) == Some(&b'}') {
                found.push(text[i + 1..i + 1 + name_len].to_string());
                i += name_len + 2;
                continue;
            }
        }
        i += 1;
    }
    found
}

fn warning_kind(debug: &str) -> String {
    debug
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or(debug)
        .to_string()
}

fn readiness(site: &Path) -> Result<(), Error> {
    let pages = discover_pages(site);
    let processor = make_processor()?;
    let mut timings: Vec<(f64, f64, String)> = Vec::new();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut unresolved: BTreeMap<String, usize> = BTreeMap::new();
    let (mut errors, mut recovered, mut no_title, mut include_problems) = (0, 0, 0, 0);
    let started = Instant::now();

    for page in &pages {
        let rel = page.strip_prefix(site).unwrap_or(page).display().to_string();
        let includes = SiteIncludes::new(site)?;
        let options = page_options(&processor, &includes)?;
        let parse_started = Instant::now();
        let mut parsed = match parse_file(page, &options) {
            Ok(parsed) => parsed,
            Err(err) => {
                errors += 1;
                println!("ERROR {rel}: {err}");
                continue;
            }
        };
        if parsed.document().header().is_none() {
            no_title += 1;
        }
        if let Some(warning) = parsed.source_recovery() {
            recovered += 1;
            println!("RECOVERED {rel}: {warning}");
        }
        for warning in parsed.take_warnings() {
            *kinds.entry(warning_kind(&format!("{:?}", warning.kind))).or_default() += 1;
        }
        for record in includes.records() {
            if record.outcome != Outcome::Loaded {
                include_problems += 1;
                println!(
                    "INCLUDE {rel}: {:?} {}",
                    record.outcome,
                    record.requested.display()
                );
            }
        }
        let parse_ms = parse_started.elapsed().as_secs_f64() * 1000.0;
        let render_started = Instant::now();
        let rendered = render(&processor, &parsed);
        timings.push((render_started.elapsed().as_secs_f64() * 1000.0, parse_ms, rel.clone()));
        match rendered {
            Ok(html) => {
                // DUMP_HTML=<dir> writes each page's HTML, for diffing two acdc revisions.
                if let Ok(dir) = env::var("DUMP_HTML") {
                    let out = Path::new(&dir).join(&rel).with_extension("html");
                    if let Some(parent) = out.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(out, &html)?;
                }
                for name in unresolved_references(&html) {
                    *unresolved.entry(name).or_default() += 1;
                }
            }
            Err(err) => {
                errors += 1;
                println!("RENDER ERROR {rel}: {err}");
            }
        }
    }

    println!("\n== Summary ({} pages in {:.2?})", pages.len(), started.elapsed());
    println!("parse or render errors:      {errors}");
    println!("pages with recovered content: {recovered}");
    println!("pages with no document title: {no_title}");
    println!("include problems:             {include_problems}");
    println!("warnings by kind:");
    for (kind, count) in &kinds {
        println!("  {count:5}  {kind}");
    }
    timings.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("slowest renders (render ms, parse ms):");
    for (render_ms, parse_ms, rel) in timings.iter().take(8) {
        println!("  {render_ms:8.1} {parse_ms:7.1}  {rel}");
    }
    println!("unresolved attribute references in output:");
    for (name, count) in &unresolved {
        println!("  {count:5}  {{{name}}}");
    }
    Ok(())
}

fn sandbox(site: &Path, page: &Path) -> Result<(), Error> {
    let processor = make_processor()?;
    let includes = SiteIncludes::new(site)?;
    let options = page_options(&processor, &includes)?;
    let parsed = parse_file(page, &options)?;
    println!("Include records for {}:", page.display());
    for record in includes.records() {
        println!(
            "  {:<11} {}  ->  {}",
            format!("{:?}", record.outcome),
            record.requested.display(),
            record.resolved.display()
        );
    }
    println!("Warnings:");
    for warning in parsed.warnings() {
        println!("  {warning}");
    }
    Ok(())
}

fn make_corpus(site: &Path, out: &Path, copies: usize) -> Result<(), Error> {
    fn copy_text(from: &Path, to: &Path) -> std::io::Result<usize> {
        let mut count = 0;
        for entry in fs::read_dir(from)?.flatten() {
            let path = entry.path();
            let target = to.join(entry.file_name());
            if path.is_dir() {
                count += copy_text(&path, &target)?;
            } else if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("adoc" | "csv" | "txt" | "py" | "sh")
            ) {
                fs::create_dir_all(to)?;
                fs::copy(&path, &target)?;
                count += 1;
            }
        }
        Ok(count)
    }
    let mut total = 0;
    for n in 0..copies {
        total += copy_text(site, &out.join(format!("copy-{n:04}")))?;
    }
    println!("copied {total} files into {}", out.display());
    Ok(())
}

/// Peak and current resident memory, from /proc (Linux only).
fn memory() -> String {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |name: &str| {
        status
            .lines()
            .find(|line| line.starts_with(name))
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|kb| kb.parse::<u64>().ok())
            .map_or_else(|| "?".to_string(), |kb| format!("{} MiB", kb / 1024))
    };
    format!("peak {}, current {}", field("VmHWM:"), field("VmRSS:"))
}

fn scale(corpus: &Path, render_pages: bool) -> Result<(), Error> {
    let pages = discover_pages(corpus);
    let bytes: u64 = pages
        .iter()
        .filter_map(|p| fs::metadata(p).ok())
        .map(|m| m.len())
        .sum();
    println!(
        "{} pages, {:.1} MiB of AsciiDoc, {} threads",
        pages.len(),
        bytes as f64 / 1_048_576.0,
        rayon::current_num_threads()
    );
    println!("before parsing: {}", memory());

    let started = Instant::now();
    let parsed: Vec<(PathBuf, ParseResult)> = pages
        .par_iter()
        .map_init(
            || make_processor().expect("processor"),
            |processor, page| {
                let includes = SiteIncludes::new(corpus).ok()?;
                let options = page_options(processor, &includes).ok()?;
                parse_file(page, &options).ok().map(|p| (page.clone(), p))
            },
        )
        .flatten()
        .collect();
    let parse_time = started.elapsed();
    println!(
        "parsed {} pages in {parse_time:.2?} ({:.0} pages/s), keeping every AST: {}",
        parsed.len(),
        parsed.len() as f64 / parse_time.as_secs_f64(),
        memory()
    );

    if render_pages {
        let started = Instant::now();
        let html_bytes: usize = parsed
            .into_par_iter()
            .map_init(
                || make_processor().expect("processor"),
                |processor, (_, parsed)| render(processor, &parsed).map_or(0, |html| html.len()),
            )
            .sum();
        let render_time = started.elapsed();
        println!(
            "rendered in {render_time:.2?} ({:.1} MiB of HTML): {}",
            html_bytes as f64 / 1_048_576.0,
            memory()
        );
    }
    Ok(())
}

