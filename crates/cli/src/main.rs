//! The `asguard` command.

use std::{
    io::{self, IsTerminal, Write as _},
    path::PathBuf,
    process::ExitCode,
    time::{Duration, Instant},
};

use asguard_core::{
    config,
    diagnostics::{Color, Diagnostic, FailureLevel, LogFormat, Reporter, Severity},
    discovery,
    index_json::Index,
};
use clap::{Parser, Subcommand, ValueEnum};

/// An AsciiDoc-native static site generator.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// The Site Directory, which holds `site.toml`.
    #[arg(long, global = true, default_value = ".", value_name = "DIR")]
    site: PathBuf,

    /// Profiles to apply, in order: a later one wins. Repeat the option or
    /// separate names with commas.
    #[arg(long, short, global = true, value_delimiter = ',', value_name = "NAME")]
    profile: Vec<String>,

    /// Set an AsciiDoc attribute that Pages can't override: `name=value`,
    /// `name`, or `name!` to unset. Repeatable.
    #[arg(long, short = 'a', global = true, value_name = "NAME[=VALUE]")]
    attribute: Vec<String>,

    /// How to write diagnostics, on standard error.
    #[arg(long, global = true, value_enum, default_value_t = Format::Human)]
    log_format: Format,

    /// When diagnostics make the exit status non-zero: `error`, `warn` (or
    /// `warning`) or `none`. Overrides `failure_level` in `site.toml`.
    #[arg(long, global = true, value_name = "LEVEL")]
    failure_level: Option<FailureLevel>,

    /// Make recovered content, undefined attributes and unknown inline macros
    /// errors. Turns on `strict` in `site.toml`.
    #[arg(long, global = true)]
    strict: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    /// For people, with source snippets.
    Human,
    /// One JSON object per line.
    Json,
}

#[derive(Subcommand)]
enum Command {
    /// Render every Page into its layout and copy the Static Files and theme
    /// Assets into the Output Folder.
    Build {
        /// Also print how long each phase took.
        #[arg(long)]
        timings: bool,
    },
    /// Run every check a build does, including rendering into layouts,
    /// without writing or copying anything.
    Check,
    /// Print the site settings with the Profiles applied, as TOML.
    Config,
    /// List every Page, Drafts included, as Indexing found it: source, URL,
    /// date, flags and title, tab-separated. Nothing is checked or written.
    Index {
        /// Write the Site Model as JSON instead, for scripts. See
        /// `docs/index-json.md`.
        #[arg(long)]
        json: bool,
    },
    /// List the files in the Content Folder and what each is: `page`,
    /// `partial`, `site-file` or `static-file`.
    Files {
        /// Only list files of these kinds. Repeat the option or separate
        /// kinds with commas.
        #[arg(long, value_delimiter = ',', value_name = "KIND")]
        kind: Vec<String>,
        /// Also list ignored files and folders, as `ignored`.
        #[arg(long)]
        ignored: bool,
    },
}

/// The `--timings` line. `tools/perf/perf.py` reads it, so keep the format.
fn timings_line(timings: &asguard_render::build::Timings, reporting: Duration) -> String {
    let ms = |duration: Duration| format!("{:.1} ms", duration.as_secs_f64() * 1000.0);
    format!(
        "Timings: Site Model {}, checks {}, rendering {}, copying {}, build {}, diagnostics {}",
        ms(timings.site_model),
        ms(timings.checks),
        ms(timings.render),
        ms(timings.copy),
        ms(timings.total),
        ms(reporting)
    )
}

/// `asguard files`.
fn files(
    site: &config::SiteConfig,
    site_dir: &std::path::Path,
    kinds: &[String],
    ignored: bool,
    reporter: &mut Reporter<io::Stderr>,
) -> Result<(), ExitCode> {
    let discovery = match discovery::discover(site, site_dir) {
        Ok(discovery) => discovery,
        Err(err) => {
            let _ = reporter.report(&Diagnostic::new(
                Severity::Error,
                "content-unreadable",
                format!("can't read the Content Folder: {err}"),
            ));
            return Err(ExitCode::FAILURE);
        }
    };
    for diagnostic in &discovery.diagnostics {
        let _ = reporter.report(diagnostic);
    }
    let known = ["page", "partial", "site-file", "static-file"];
    if let Some(unknown) = kinds.iter().find(|kind| !known.contains(&kind.as_str())) {
        let _ = reporter.report(&Diagnostic::new(
            Severity::Error,
            "unknown-kind",
            format!("`--kind {unknown}` isn't one of {}", known.join(", ")),
        ));
        return Err(ExitCode::FAILURE);
    }
    let mut out = io::stdout().lock();
    for file in &discovery.files {
        let kind = file.kind.to_string();
        if kinds.is_empty() || kinds.contains(&kind) {
            let _ = writeln!(out, "{kind}\t{}", discovery::slash_path(&file.path));
        }
    }
    if ignored {
        for path in &discovery.ignored {
            let _ = writeln!(out, "ignored\t{}", discovery::slash_path(path));
        }
    }
    Ok(())
}

/// `asguard index`: the Site Model as JSON, or one tab-separated line per
/// Page.
fn index(
    site: &config::SiteConfig,
    site_dir: &std::path::Path,
    json: bool,
    reporter: &mut Reporter<io::Stderr>,
) {
    let report = asguard_render::build::index(site, site_dir);
    for diagnostic in &report.diagnostics {
        let _ = reporter.report(diagnostic);
    }
    let mut out = io::stdout().lock();
    if json {
        let index = Index::new(site, &report.site);
        let _ = serde_json::to_writer_pretty(&mut out, &index);
        let _ = writeln!(out);
        return;
    }
    for page in &report.site.pages {
        let meta = &page.meta;
        let date = meta
            .pubdate
            .as_ref()
            .or(meta.draftdate.as_ref())
            .map_or_else(
                || "-".to_owned(),
                |date| date.strftime("%Y-%m-%d").to_string(),
            );
        let flags: Vec<&str> = [(meta.draft, "draft"), (meta.unlisted, "unlisted")]
            .into_iter()
            .filter_map(|(set, flag)| set.then_some(flag))
            .collect();
        let flags = if flags.is_empty() {
            "-".to_owned()
        } else {
            flags.join(",")
        };
        let _ = writeln!(
            out,
            "{}\t{}\t{date}\t{flags}\t{}",
            discovery::slash_path(&page.source),
            page.url,
            meta.title.as_deref().unwrap_or("")
        );
    }
}

/// `1 Page`, `2 Pages`.
fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let format = match cli.log_format {
        Format::Human => LogFormat::Human,
        Format::Json => LogFormat::Json,
    };
    let color = if io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
        Color::Always
    } else {
        Color::Never
    };
    let mut reporter = Reporter::new(io::stderr(), format, color, &cli.site);

    let mut site = match config::load(&cli.site, &cli.profile) {
        Ok(site) => site,
        Err(err) => {
            // No build can run without the settings, whatever the failure level.
            let _ = reporter.report(&Diagnostic::from_config_error(&err));
            return ExitCode::FAILURE;
        }
    };
    if let Err(message) = site.lock_cli_attributes(&cli.attribute) {
        let _ = reporter.report(&Diagnostic::new(Severity::Error, "cli-attribute", message));
        return ExitCode::FAILURE;
    }
    let failure_level = cli.failure_level.unwrap_or(site.failure_level);
    if cli.strict {
        site.strict = true;
    }

    match cli.command {
        Command::Config => match toml::to_string(&site) {
            Ok(text) => print!("{text}"),
            Err(err) => {
                eprintln!("error: {err}");
                return ExitCode::FAILURE;
            }
        },
        Command::Build { timings } => {
            let report = asguard_render::build::build(&site, &cli.site);
            let reporting = Instant::now();
            for diagnostic in &report.diagnostics {
                let _ = reporter.report(diagnostic);
            }
            let reporting = reporting.elapsed();
            let drafts = if report.drafts == 0 {
                String::new()
            } else {
                format!(" ({} not published)", count(report.drafts, "Draft"))
            };
            println!(
                "Wrote {}{drafts}, copied {} ({} already up to date) to {}",
                count(report.pages, "Page"),
                count(report.copied, "file"),
                report.unchanged,
                cli.site.join(&site.output).display()
            );
            if timings {
                println!("{}", timings_line(&report.timings, reporting));
            }
        }
        Command::Check => {
            let report = asguard_render::build::check(&site, &cli.site);
            for diagnostic in &report.diagnostics {
                let _ = reporter.report(diagnostic);
            }
            let drafts = if report.drafts == 0 {
                String::new()
            } else {
                format!(" and {} not published", count(report.drafts, "Draft"))
            };
            println!(
                "Checked {}{drafts}: {}, {}",
                count(report.pages, "Page"),
                count(reporter.errors(), "error"),
                count(reporter.warnings(), "warning"),
            );
        }
        Command::Index { json } => index(&site, &cli.site, json, &mut reporter),
        Command::Files { kind, ignored } => {
            if let Err(code) = files(&site, &cli.site, &kind, ignored, &mut reporter) {
                return code;
            }
        }
    }

    if reporter.fails(failure_level) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
