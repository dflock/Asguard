//! The `asguard` command.

use std::{path::PathBuf, process::ExitCode};

use asguard_core::config;
use clap::{Parser, Subcommand};

/// An AsciiDoc-native static site generator.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// The site directory, which holds `site.toml`.
    #[arg(long, global = true, default_value = ".", value_name = "DIR")]
    site: PathBuf,

    /// Profiles to apply, in order: a later one wins. Repeat the option or
    /// separate names with commas.
    #[arg(long, short, global = true, value_delimiter = ',', value_name = "NAME")]
    profile: Vec<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the site settings with the Profiles applied, as TOML.
    Config,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Config => match config::load(&cli.site, &cli.profile) {
            Ok(site) => match toml::to_string(&site) {
                Ok(text) => {
                    print!("{text}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    ExitCode::FAILURE
                }
            },
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
    }
}
