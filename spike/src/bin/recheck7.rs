//! Seventh recheck (acdc `7a478781c`): try the new upstream features on the
//! site.
//!
//!   cargo run --release --bin recheck7 -- ../refs/content
//!
//! 1. `attribute-missing=warn` in body text (#621)
//! 2. `source-highlighter` values (#627)
//! 3. `with_conceal_paths` (#622)
//! 4. the conversion-time reference resolver (#649) mapping the migrated
//!    `{filename}` links to Pelican URLs, with no extension registry

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    fs,
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use acdc_converters_core::{
    Converter as _, Diagnostics, Options as COpts, WarningSource, xref::ReferenceResolution,
};
use acdc_converters_html::{Converter, RenderOptions};
use acdc_parser::{Options, SafeMode, parse, parse_file};

type Error = Box<dyn std::error::Error>;

fn main() -> Result<(), Error> {
    let site = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "../refs/content".into()));
    let site = site.canonicalize()?;
    missing_attributes(&site)?;
    highlighter()?;
    conceal(&site)?;
    resolver(&site)?;
    Ok(())
}

fn pages(site: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.path());
        for entry in entries {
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
    let mut out = Vec::new();
    walk(site, &mut out);
    out
}

fn missing_attributes(site: &Path) -> Result<(), Error> {
    println!("== 1. attribute-missing=warn");
    let options = Options::builder()
        .with_safe_mode(SafeMode::Unsafe)
        .with_attribute("attribute-missing", "warn")
        .build()?;
    let mut by_name: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0;
    let mut first = None;
    for page in pages(site) {
        let parsed = parse_file(&page, &options)?;
        for warning in parsed.warnings() {
            if format!("{:?}", warning.kind).contains("MissingAttribute") {
                total += 1;
                let text = warning.to_string();
                let name = text
                    .rsplit("missing attribute: ")
                    .next()
                    .unwrap_or("?")
                    .to_string();
                *by_name.entry(name).or_default() += 1;
                first.get_or_insert(text);
            }
        }
    }
    println!("MissingAttribute warnings: {total} {by_name:?}");
    if let Some(first) = first {
        println!("example: {first}");
    }
    Ok(())
}

fn highlighter() -> Result<(), Error> {
    println!("\n== 2. source-highlighter values");
    for value in [Some("rouge"), Some("syntect"), Some("giallo"), Some(""), Some("none"), None] {
        let header = match value {
            Some(v) => format!(":source-highlighter: {v}\n"),
            None => String::new(),
        };
        let src = format!("= T\n{header}\n[source,rust]\n----\nfn main() {{}}\n----\n");
        let parsed = parse(&src, &Options::builder().build()?)?;
        let conv = Converter::new(COpts::builder().embedded(true).build(), Options::builder())?;
        let mut out = Vec::new();
        let mut warnings = Vec::new();
        let source = WarningSource::new("html");
        conv.convert_to_writer(
            parsed.document(),
            &mut out,
            &RenderOptions { embedded: true, ..RenderOptions::default() },
            &mut Diagnostics::new(&source, &mut warnings),
        )?;
        let html = String::from_utf8(out)?;
        println!(
            "{:<10} highlighted={} warnings={}",
            format!("{value:?}"),
            html.contains("style=\"color") || html.contains("<span class=\"g"),
            warnings.len()
        );
    }
    Ok(())
}

fn conceal(site: &Path) -> Result<(), Error> {
    println!("\n== 3. with_conceal_paths");
    let page = site.join("pages/403.adoc");
    for conceal in [false, true] {
        let options = Options::builder()
            .with_safe_mode(SafeMode::Unsafe)
            .with_conceal_paths(conceal)
            .build()?;
        let parsed = parse_file(&page, &options)?;
        let attrs = parsed.document().attributes();
        let get = |n: &str| attrs.get(n).and_then(|v| v.text()).unwrap_or("-").to_string();
        println!(
            "conceal={conceal}: docdir={} docfile={} user-home={}",
            get("docdir"),
            get("docfile"),
            get("user-home")
        );
    }
    Ok(())
}

thread_local! {
    /// The page being converted on this thread, relative to the site root.
    static CURRENT: RefCell<PathBuf> = RefCell::new(PathBuf::new());
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn resolver(site: &Path) -> Result<(), Error> {
    println!("\n== 4. reference resolver for the migrated {{filename}} links");
    // Migrate a copy, as the plan's migration does.
    let copy = PathBuf::from("/tmp/claude-1000/s/266854158453/scratchpad/content-migrated");
    let _ = fs::remove_dir_all(&copy);
    copy_migrated(site, &copy, site)?;

    // A stand-in Site Model: source path → Pelican URL.
    let mut urls: HashMap<PathBuf, String> = HashMap::new();
    for page in pages(&copy) {
        let raw = fs::read_to_string(&page)?;
        let get = |key: &str| {
            raw.lines()
                .find_map(|l| l.strip_prefix(key).map(|v| v.trim().to_string()))
        };
        let rel = page.strip_prefix(&copy)?.to_path_buf();
        let Some(slug) = get(":slug:") else { continue };
        let url = if rel.starts_with("pages") {
            format!("/pages/{slug}.html")
        } else if let Some(date) = get(":date:") {
            let d: Vec<&str> = date.split(|c| c == '-' || c == ' ').collect();
            format!("/blog/{}/{}/{}/{slug}/", d[0], d[1], d[2])
        } else {
            continue;
        };
        urls.insert(rel, url);
    }
    let urls = Arc::new(urls);
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));

    let lookup = {
        let urls = Arc::clone(&urls);
        let calls = Arc::clone(&calls);
        move |xref: acdc_parser::ast::CrossReferenceRef<'_>| {
            calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if xref.target_is_local() {
                return None;
            }
            let (path, fragment) = match xref.target().split_once('#') {
                Some((p, f)) => (p, Some(f)),
                None => (xref.target(), None),
            };
            // The file the xref is written in: the page, or the last include.
            let page = CURRENT.with(|c| c.borrow().clone());
            let mut from = page.clone();
            if let Some(chain) = xref.location().start().include_chain() {
                for file in chain {
                    from = normalize(&from.parent().unwrap_or(Path::new("")).join(file));
                }
            }
            let target = if let Some(rooted) = path.strip_prefix('/') {
                PathBuf::from(rooted)
            } else {
                normalize(&from.parent().unwrap_or(Path::new("")).join(path))
            };
            let Some(url) = urls.get(&target) else {
                println!("  resolver: no page for {} (from {})", xref.target(), from.display());
                return None;
            };
            Some(ReferenceResolution {
                url: Some(match fragment {
                    Some(f) => format!("{url}#{f}"),
                    None => url.clone(),
                }),
                text: None,
            })
        }
    };
    let conv = Converter::new(
        COpts::builder()
            .embedded(true)
            .safe_mode(SafeMode::Unsafe)
            .reference_resolver(lookup)
            .build(),
        Options::builder().with_safe_mode(SafeMode::Unsafe),
    )?;
    let options = conv.parser_options().clone();
    let render = RenderOptions { embedded: true, ..RenderOptions::default() };
    let (mut resolved, mut unresolved) = (0, Vec::new());
    let mut t_shared = 0.0;
    for page in pages(&copy) {
        let rel = page.strip_prefix(&copy)?.to_path_buf();
        let parsed = parse_file(&page, &options)?;
        CURRENT.with(|c| *c.borrow_mut() = rel.clone());
        let started = Instant::now();
        let html = conv.convert_to_string(parsed.document(), &render)?;
        t_shared += started.elapsed().as_secs_f64();
        for href in html.split("href=\"").skip(1) {
            let href = &href[..href.find('"').unwrap_or(0)];
            if href.starts_with("/blog/") || href.starts_with("/pages/") {
                resolved += 1;
                println!("  {} -> {href}", rel.display());
            } else if href.contains(".html") && !href.starts_with("http") {
                unresolved.push(format!("{} -> {href}", rel.display()));
            }
        }
    }
    println!("resolved {resolved} links; resolver called {} times", calls.load(std::sync::atomic::Ordering::Relaxed));
    for u in &unresolved {
        println!("  UNRESOLVED {u}");
    }

    // Cost of a converter per page, against one per thread.
    let started = Instant::now();
    for _ in 0..1000 {
        let c = Converter::new(
            COpts::builder().embedded(true).safe_mode(SafeMode::Unsafe).build(),
            Options::builder().with_safe_mode(SafeMode::Unsafe),
        )?;
        std::hint::black_box(&c);
    }
    println!(
        "Converter::new: {:.1} µs each; all renders with the shared converter {:.0} ms",
        started.elapsed().as_secs_f64() * 1e3,
        t_shared * 1e3
    );
    Ok(())
}

/// Copy the site, turning `link:{filename}X++[` into `xref:X[`.
fn copy_migrated(dir: &Path, out: &Path, root: &Path) -> Result<(), Error> {
    fs::create_dir_all(out)?;
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let target = out.join(entry.file_name());
        if path.is_dir() {
            copy_migrated(&path, &target, root)?;
        } else if path.extension().is_some_and(|e| e == "adoc") {
            let mut text = fs::read_to_string(&path)?;
            const FROM: &str = "link:++{filename}";
            while let Some(start) = text.find(FROM) {
                let rest = &text[start + FROM.len()..];
                let Some(end) = rest.find("++[") else { break };
                let target_path = rest[..end].to_string();
                text.replace_range(start..start + FROM.len() + end + 3, &format!("xref:{target_path}["));
            }
            fs::write(&target, text)?;
        } else if path.is_file() {
            let _ = fs::copy(&path, &target);
        }
    }
    let _ = root;
    Ok(())
}
