//! How long the Site Model takes to build for a site (issue #12):
//! discovery, parsing and Indexing, without rendering's share.
//!
//! ```sh
//! cargo run --release -p asguard-render --example site_model -- SITE_DIR
//! ```
//!
//! It runs a full build, so it writes the site's Output Folder too.

use std::{env, path::PathBuf, process::ExitCode};

use asguard_core::config;
use asguard_render::build::build;

fn main() -> ExitCode {
    let Some(site_dir) = env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: site_model SITE_DIR");
        return ExitCode::FAILURE;
    };
    let site = match config::load(&site_dir, &[]) {
        Ok(site) => site,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let report = build(&site, &site_dir);
    let model = &report.site;
    let count =
        |f: fn(&asguard_core::site::Page) -> usize| model.pages.iter().map(f).sum::<usize>();
    println!(
        "Site Model: {} Pages ({} Drafts), {} Static Files, {} anchors, {} xrefs, {} links, {} images, in {:.0?}",
        model.pages.len(),
        model.pages.iter().filter(|page| page.meta.draft).count(),
        model.static_files.len(),
        count(|page| page.anchors.len()),
        count(|page| page.xrefs.len()),
        count(|page| page.links.len()),
        count(|page| page.images.len()),
        report.timings.site_model,
    );
    ExitCode::SUCCESS
}
