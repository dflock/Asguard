//! The `asguard` command.

use std::{
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
};

use asguard_core::{
    config,
    diagnostics::{Color, Diagnostic, FailureLevel, LogFormat, Reporter, Severity},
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
    /// Print the site settings with the Profiles applied, as TOML.
    Config,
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

    match cli.command {
        Command::Config => match toml::to_string(&site) {
            Ok(text) => print!("{text}"),
            Err(err) => {
                eprintln!("error: {err}");
                return ExitCode::FAILURE;
            }
        },
    }

    if reporter.fails(failure_level) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
