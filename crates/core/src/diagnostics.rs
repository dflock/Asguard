//! Diagnostics (plan v5 §4 "The build as a validator", issue #6).
//!
//! Every problem Asguard reports is a [`Diagnostic`]: acdc's warnings and
//! parse errors, include problems, `site.toml` errors and, later, Asguard's
//! own checks. A [`Reporter`] writes them for people (miette, with source
//! snippets and the include chain) or as one JSON object per line, and counts
//! them for the [`FailureLevel`].

use std::{
    fmt, fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
    str::FromStr,
};

use acdc_parser::{
    DiagnosticSeverity, IncludeSourceErrorKind, ParseResult, SourceLocation, Warning, WarningKind,
    ast::LocationRef,
};
use miette::{GraphicalReportHandler, GraphicalTheme, LabeledSpan, NamedSource, SourceSpan};
use serde::{Deserialize, Serialize};

use crate::{
    config::{ConfigError, Located},
    includes::{Outcome, SiteIncludes, include_limit_advice},
};

/// How serious a diagnostic is. Ordered from least to most serious.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Information. Never fails a build.
    Info,
    /// Fails a build with `--failure-level warn`.
    Warning,
    /// Fails a build unless `--failure-level none`.
    Error,
}

/// When a build exits with a non-zero status. Output is written either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FailureLevel {
    /// Fail on any error.
    #[default]
    Error,
    /// Fail on any warning or error.
    #[serde(alias = "warning")]
    Warn,
    /// Never fail because of diagnostics.
    None,
}

impl FailureLevel {
    /// Whether a diagnostic of `severity` fails the build.
    #[must_use]
    pub fn fails_on(self, severity: Severity) -> bool {
        match self {
            Self::Error => severity >= Severity::Error,
            Self::Warn => severity >= Severity::Warning,
            Self::None => false,
        }
    }
}

impl FromStr for FailureLevel {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "error" => Ok(Self::Error),
            "warn" | "warning" => Ok(Self::Warn),
            "none" => Ok(Self::None),
            other => Err(format!(
                "unknown failure level `{other}`: use `error`, `warn` or `none`"
            )),
        }
    }
}

/// A place in a file. Line and column are 1-based; the column counts
/// characters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    /// The file.
    pub file: PathBuf,
    /// The line, if known.
    pub line: Option<u32>,
    /// The column, if known.
    pub column: Option<u32>,
}

/// One problem to report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// How serious it is.
    pub severity: Severity,
    /// A stable, kebab-case name for the kind of problem, such as
    /// `missing-attribute` or `include-refused`.
    pub code: String,
    /// What's wrong, without the location.
    pub message: String,
    /// How to fix it, when there's advice.
    pub advice: Option<String>,
    /// Where it is.
    pub place: Option<Place>,
    /// Where `place`'s file was included from, innermost first. Empty for a
    /// problem in the Page itself.
    pub included_from: Vec<Place>,
}

impl Diagnostic {
    /// A diagnostic with no place.
    #[must_use]
    pub fn new(severity: Severity, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity,
            code: code.into(),
            message: message.into(),
            advice: None,
            place: None,
            included_from: Vec::new(),
        }
    }

    /// Add advice.
    #[must_use]
    pub fn with_advice(mut self, advice: impl Into<String>) -> Self {
        self.advice = Some(advice.into());
        self
    }

    /// Set the place.
    #[must_use]
    pub fn at(mut self, file: impl Into<PathBuf>, line: u32, column: u32) -> Self {
        self.place = Some(Place {
            file: file.into(),
            line: Some(line),
            column: Some(column),
        });
        self
    }

    /// An acdc warning from parsing a Page whose includes are `tree`.
    #[must_use]
    pub fn from_warning(warning: &Warning, tree: &IncludeTree) -> Self {
        let (severity, code, message) = match &warning.kind {
            WarningKind::IncludeSource { error, .. } => {
                let reason = error.to_string();
                let code = if reason.starts_with(crate::includes::REFUSED) {
                    "include-refused"
                } else if error.kind() == IncludeSourceErrorKind::NotFound {
                    "include-not-found"
                } else {
                    "include-unreadable"
                };
                (
                    Severity::Error,
                    code.to_owned(),
                    format!("include {reason}"),
                )
            }
            kind => (
                match warning.severity() {
                    DiagnosticSeverity::Info => Severity::Info,
                    DiagnosticSeverity::Error => Severity::Error,
                    _ => Severity::Warning,
                },
                warning_code(kind),
                kind.to_string(),
            ),
        };
        let mut diagnostic = Self::new(severity, code, message);
        diagnostic.advice = warning.advice().map(str::to_owned);
        if let Some(location) = warning.source_location() {
            diagnostic.locate(location, tree);
        }
        diagnostic
    }

    /// A warning from converting a Page to HTML, such as a source language
    /// the highlighter doesn't know.
    #[must_use]
    pub fn from_converter_warning(
        warning: &acdc_converters_core::Warning,
        tree: &IncludeTree,
    ) -> Self {
        let mut diagnostic = Self::new(
            Severity::Warning,
            "converter-warning",
            warning.message.clone().into_owned(),
        );
        diagnostic.advice = warning.advice().map(str::to_owned);
        match warning.source_location() {
            Some(location) => diagnostic.locate(location, tree),
            None => {
                diagnostic.place = Some(Place {
                    file: tree.page.clone(),
                    line: None,
                    column: None,
                });
            }
        }
        diagnostic
    }

    /// A parse that failed. `tree` holds the includes read before it failed.
    #[must_use]
    pub fn from_parse_error(error: &acdc_parser::Error, tree: &IncludeTree) -> Self {
        let limit = include_limit_advice(error);
        let code = if limit.is_some() {
            "include-too-large"
        } else {
            "parse-error"
        };
        let mut diagnostic = Self::new(Severity::Error, code, error.to_string());
        diagnostic.advice = limit.or_else(|| error.advice().map(str::to_owned));
        match error.location() {
            Some(location) => diagnostic.locate(location, tree),
            None => {
                diagnostic.place = Some(Place {
                    file: tree.page.clone(),
                    line: None,
                    column: None,
                });
            }
        }
        diagnostic
    }

    /// A `site.toml` that couldn't be used.
    #[must_use]
    pub fn from_config_error(error: &ConfigError) -> Self {
        match error {
            ConfigError::Invalid(Located {
                path,
                line_column,
                message,
                ..
            }) => {
                let mut diagnostic = Self::new(Severity::Error, "site-config", message.clone());
                diagnostic.place = Some(Place {
                    file: path.clone(),
                    line: line_column.and_then(|(line, _)| u32::try_from(line).ok()),
                    column: line_column.and_then(|(_, column)| u32::try_from(column).ok()),
                });
                diagnostic
            }
            ConfigError::Read { path, source } => {
                let mut diagnostic = Self::new(
                    Severity::Error,
                    "site-config",
                    format!("can't read it: {source}"),
                );
                diagnostic.place = Some(Place {
                    file: path.clone(),
                    line: None,
                    column: None,
                });
                diagnostic
            }
            ConfigError::UnknownProfile { .. } => {
                Self::new(Severity::Error, "unknown-profile", error.to_string())
            }
        }
    }

    fn locate(&mut self, location: &SourceLocation, tree: &IncludeTree) {
        let start = &location.location.start;
        let file = location
            .file
            .as_deref()
            .map_or_else(|| tree.page.clone(), normalize);
        self.included_from = match &start.file {
            Some(chain) => include_sites(&tree.page, chain),
            None => tree.sites(&file),
        };
        self.place = Some(Place {
            file,
            line: Some(start.line),
            column: Some(start.column),
        });
    }
}

/// The codes that strict mode (`--strict`, `strict` in `site.toml`) makes
/// errors: undefined attributes, unknown inline macros, a Tag or Category
/// spelt two ways, and acdc's warnings
/// for recovered content, the kinds acdc's `ParseResult::source_recovery`
/// counts, at the pin. Include problems are errors already.
pub const STRICT_CODES: &[&str] = &[
    "missing-attribute",
    "unknown-inline-macro",
    "taxonomy-spelling",
    "content-recovery",
    "conditional-error",
    "unsupported-counter",
    "unterminated-delimited-block",
    "unterminated-table",
    "table-unknown-format",
    "table-incomplete-row",
    "table-cell-overflow",
    "table-column-count",
];

/// Make the diagnostics in [`STRICT_CODES`] errors.
pub fn make_strict(diagnostics: &mut [Diagnostic]) {
    for diagnostic in diagnostics {
        if STRICT_CODES.contains(&diagnostic.code.as_str()) {
            diagnostic.severity = Severity::Error;
        }
    }
}

/// The diagnostics from parsing a Page: acdc's warnings, in order.
#[must_use]
pub fn diagnostics(parsed: &ParseResult, tree: &IncludeTree) -> Vec<Diagnostic> {
    parsed
        .warnings()
        .iter()
        .map(|warning| Diagnostic::from_warning(warning, tree))
        .collect()
}

/// A Page and the files it included, for finding where a file was included
/// from.
///
/// acdc gives the include chain for some warnings but not for others (those
/// from reading includes, and table warnings), and never the line of each
/// include directive. So Asguard finds the chain itself: the file that
/// included a file is the Page or a loaded include with a matching
/// `include::` directive.
#[derive(Clone, Debug)]
pub struct IncludeTree {
    page: PathBuf,
    /// The Page and each loaded include, with their text.
    files: Vec<(PathBuf, String)>,
}

impl IncludeTree {
    /// The tree for `page` and the includes `includes` recorded.
    #[must_use]
    pub fn new(page: &Path, includes: &SiteIncludes) -> Self {
        let page = normalize(page);
        let mut files: Vec<(PathBuf, String)> = Vec::new();
        let paths = std::iter::once(page.clone()).chain(
            includes
                .records()
                .into_iter()
                .filter(|record| record.outcome == Outcome::Loaded)
                .map(|record| normalize(&record.requested)),
        );
        for path in paths {
            if !files.iter().any(|(known, _)| *known == path)
                && let Ok(text) = fs::read_to_string(&path)
            {
                files.push((path, text));
            }
        }
        Self { page, files }
    }

    /// A tree for a Page with no includes.
    #[must_use]
    pub fn page_only(page: &Path) -> Self {
        let page = normalize(page);
        let files = fs::read_to_string(&page).map_or_default(|text| vec![(page.clone(), text)]);
        Self { page, files }
    }

    /// Where an acdc node starts: its file, line and column, and where that
    /// file was included from, innermost first.
    #[must_use]
    pub fn place(&self, location: LocationRef<'_>) -> (Place, Vec<Place>) {
        let start = location.start();
        let chain: Vec<String> = start
            .include_chain()
            .map_or_else(Vec::new, |chain| chain.map(str::to_owned).collect());
        let mut file = self.page.clone();
        for target in &chain {
            let dir = file.parent().map_or_default(Path::to_owned);
            file = normalize(&dir.join(target));
        }
        let included_from = if chain.is_empty() {
            Vec::new()
        } else {
            include_sites(&self.page, &chain)
        };
        let place = Place {
            file,
            line: Some(start.line()),
            column: Some(start.column()),
        };
        (place, included_from)
    }

    /// The files the Page included, in the order they were first read.
    pub fn includes(&self) -> impl Iterator<Item = &Path> {
        self.files
            .iter()
            .map(|(file, _)| file.as_path())
            .filter(|file| *file != self.page)
    }

    /// Where `file` was included from, innermost first, up to the Page.
    fn sites(&self, file: &Path) -> Vec<Place> {
        let mut sites = Vec::new();
        let mut current = normalize(file);
        while current != self.page && sites.len() < self.files.len() {
            let Some(site) = self.including(&current) else {
                break;
            };
            current.clone_from(&site.file);
            sites.push(site);
        }
        sites
    }

    /// The first file, and its directive, that includes `target`.
    fn including(&self, target: &Path) -> Option<Place> {
        self.files.iter().find_map(|(file, text)| {
            if file == target {
                return None;
            }
            let dir = file.parent().unwrap_or(Path::new(""));
            directives(text)
                .find(|(_, _, written)| resolves(dir, written, target))
                .map(|(line, column, _)| Place {
                    file: file.clone(),
                    line: Some(line),
                    column: Some(column),
                })
        })
    }
}

/// Whether the directive target `written`, in a file in `dir`, names
/// `target`. A target with attribute references matches on its literal tail.
fn resolves(dir: &Path, written: &str, target: &Path) -> bool {
    match written.rfind('}') {
        None => normalize(&dir.join(written)) == target,
        Some(end) => {
            let tail = &written[end + 1..];
            !tail.is_empty() && target.to_string_lossy().ends_with(tail)
        }
    }
}

/// acdc's warning kind as kebab-case, such as `missing-attribute`. acdc has
/// no public name for its kinds, so this comes from the variant name.
fn warning_code(kind: &WarningKind) -> String {
    let debug = format!("{kind:?}");
    let name = debug
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("warning");
    let mut code = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                code.push('-');
            }
            code.extend(c.to_lowercase());
        } else {
            code.push(c);
        }
    }
    code
}

/// Where each file in `chain` was included, innermost first.
///
/// acdc gives the chain as include targets (after attribute substitution),
/// outermost first, but not where each include directive is. So each
/// including file is worked out from the one before, starting at `page`,
/// and searched for the directive.
fn include_sites(page: &Path, chain: &[String]) -> Vec<Place> {
    let mut sites = Vec::with_capacity(chain.len());
    let mut including = normalize(page);
    for target in chain {
        let found = fs::read_to_string(&including)
            .ok()
            .and_then(|text| find_include(&text, target));
        sites.push(Place {
            file: including.clone(),
            line: found.map(|(line, _)| line),
            column: found.map(|(_, column)| column),
        });
        let dir = including.parent().map_or_default(Path::to_owned);
        including = normalize(&dir.join(target));
    }
    sites.reverse();
    sites
}

/// The first `include::` directive in `text` for `target`, as 1-based line
/// and column. A directive written with attribute references, such as
/// `include::{partials}/a.adoc[]`, matches a target ending in its literal
/// tail (`/a.adoc`).
fn find_include(text: &str, target: &str) -> Option<(u32, u32)> {
    directives(text)
        .find(|(_, _, written)| {
            *written == target
                || written
                    .rfind('}')
                    .map(|end| &written[end + 1..])
                    .is_some_and(|tail| !tail.is_empty() && target.ends_with(tail))
        })
        .map(|(line, column, _)| (line, column))
}

/// Each `include::` directive in `text`: 1-based line and column, and the
/// target as written.
fn directives(text: &str) -> impl Iterator<Item = (u32, u32, &str)> {
    text.lines().enumerate().filter_map(|(index, line)| {
        let trimmed = line.trim_start();
        let written = trimmed.strip_prefix("include::")?.split_once('[')?.0;
        let column = line.chars().count() - trimmed.chars().count() + 1;
        Some((
            u32::try_from(index + 1).ok()?,
            u32::try_from(column).ok()?,
            written,
        ))
    })
}

/// Remove `.` and `..` without touching the filesystem.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// How diagnostics are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogFormat {
    /// For people: miette, with source snippets and the include chain.
    #[default]
    Human,
    /// One JSON object per line.
    Json,
}

/// Whether human output uses colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    /// Colour.
    Always,
    /// No colour.
    #[default]
    Never,
}

/// Writes diagnostics and counts them.
pub struct Reporter<W: Write> {
    out: W,
    format: LogFormat,
    color: Color,
    root: PathBuf,
    worst: Option<Severity>,
    errors: usize,
    warnings: usize,
}

impl<W: Write> Reporter<W> {
    /// A reporter that writes to `out`. Paths inside `root`, the Site
    /// Directory, are shown relative to it.
    pub fn new(out: W, format: LogFormat, color: Color, root: &Path) -> Self {
        Self {
            out,
            format,
            color,
            root: absolute(root),
            worst: None,
            errors: 0,
            warnings: 0,
        }
    }

    /// Write one diagnostic.
    ///
    /// # Errors
    ///
    /// Returns the error from writing.
    pub fn report(&mut self, diagnostic: &Diagnostic) -> io::Result<()> {
        self.worst = self.worst.max(Some(diagnostic.severity));
        match diagnostic.severity {
            Severity::Error => self.errors += 1,
            Severity::Warning => self.warnings += 1,
            Severity::Info => {}
        }
        match self.format {
            LogFormat::Human => {
                let text = self.human(diagnostic);
                self.out.write_all(text.as_bytes())
            }
            LogFormat::Json => {
                let json =
                    serde_json::to_string(&self.json(diagnostic)).map_err(io::Error::other)?;
                writeln!(self.out, "{json}")
            }
        }
    }

    /// The number of errors reported.
    #[must_use]
    pub fn errors(&self) -> usize {
        self.errors
    }

    /// The number of warnings reported.
    #[must_use]
    pub fn warnings(&self) -> usize {
        self.warnings
    }

    /// Whether the diagnostics so far fail the build at `level`.
    #[must_use]
    pub fn fails(&self, level: FailureLevel) -> bool {
        self.worst.is_some_and(|worst| level.fails_on(worst))
    }

    /// Take back the writer.
    pub fn into_inner(self) -> W {
        self.out
    }

    fn display(&self, path: &Path) -> String {
        let path = absolute(path);
        path.strip_prefix(&self.root)
            .unwrap_or(&path)
            .display()
            .to_string()
    }

    fn json(&self, diagnostic: &Diagnostic) -> JsonDiagnostic {
        let place = |place: &Place| JsonPlace {
            file: self.display(&place.file),
            line: place.line,
            column: place.column,
        };
        let at = diagnostic.place.as_ref().map(place);
        JsonDiagnostic {
            severity: diagnostic.severity,
            code: diagnostic.code.clone(),
            message: diagnostic.message.clone(),
            file: at.as_ref().map(|at| at.file.clone()),
            line: at.as_ref().and_then(|at| at.line),
            column: at.as_ref().and_then(|at| at.column),
            advice: diagnostic.advice.clone(),
            included_from: diagnostic.included_from.iter().map(place).collect(),
        }
    }

    fn human(&self, diagnostic: &Diagnostic) -> String {
        let theme = match self.color {
            Color::Always => GraphicalTheme::unicode(),
            Color::Never => GraphicalTheme::unicode_nocolor(),
        };
        let handler = GraphicalReportHandler::new_themed(theme);
        let report = self.miette(diagnostic);
        let mut text = String::new();
        if handler.render_report(&mut text, &report).is_err() {
            text = format!("{}\n", report.message);
        }
        text
    }

    fn miette(&self, diagnostic: &Diagnostic) -> Report {
        let (source, labels, title) = match &diagnostic.place {
            Some(place) => self.snippet(place, "here"),
            None => (None, Vec::new(), String::new()),
        };
        let message = if title.is_empty() {
            diagnostic.message.clone()
        } else {
            format!("{title}: {}", diagnostic.message)
        };
        let related = diagnostic
            .included_from
            .iter()
            .map(|site| {
                let (source, labels, title) = self.snippet(site, "included here");
                Report {
                    message: format!("{title}: included from here"),
                    code: None,
                    severity: miette::Severity::Advice,
                    help: None,
                    source,
                    labels,
                    related: Vec::new(),
                }
            })
            .collect();
        Report {
            message,
            code: Some(diagnostic.code.clone()),
            severity: match diagnostic.severity {
                Severity::Info => miette::Severity::Advice,
                Severity::Warning => miette::Severity::Warning,
                Severity::Error => miette::Severity::Error,
            },
            help: diagnostic.advice.clone(),
            source,
            labels,
            related,
        }
    }

    /// The file as a miette source, a label at the place, and a
    /// `file:line:column` title.
    fn snippet(
        &self,
        place: &Place,
        label: &str,
    ) -> (Option<NamedSource<String>>, Vec<LabeledSpan>, String) {
        let name = self.display(&place.file);
        let title = match (place.line, place.column) {
            (Some(line), Some(column)) => format!("{name}:{line}:{column}"),
            (Some(line), None) => format!("{name}:{line}"),
            _ => name.clone(),
        };
        let Some(line) = place.line else {
            return (None, Vec::new(), title);
        };
        let Ok(text) = fs::read_to_string(&place.file) else {
            return (None, Vec::new(), title);
        };
        let Some(offset) = byte_offset(&text, line, place.column.unwrap_or(1)) else {
            return (None, Vec::new(), title);
        };
        let length = text[offset..]
            .chars()
            .next()
            .filter(|c| *c != '\n')
            .map_or(0, char::len_utf8);
        let span = SourceSpan::new(offset.into(), length);
        (
            Some(NamedSource::new(name, text)),
            vec![LabeledSpan::new_with_span(Some(label.to_owned()), span)],
            title,
        )
    }
}

/// The byte offset of a 1-based line and character column.
fn byte_offset(text: &str, line: u32, column: u32) -> Option<usize> {
    let mut start = 0;
    for _ in 1..line {
        start += text[start..].find('\n')? + 1;
    }
    let rest = &text[start..];
    let line_text = rest.split('\n').next().unwrap_or(rest);
    let skip = usize::try_from(column.saturating_sub(1)).ok()?;
    let within = line_text
        .char_indices()
        .nth(skip)
        .map_or(line_text.len(), |(index, _)| index);
    Some(start + within)
}

fn absolute(path: &Path) -> PathBuf {
    normalize(&std::path::absolute(path).unwrap_or_else(|_| path.to_owned()))
}

#[derive(Serialize)]
struct JsonDiagnostic {
    severity: Severity,
    code: String,
    message: String,
    file: Option<String>,
    line: Option<u32>,
    column: Option<u32>,
    advice: Option<String>,
    included_from: Vec<JsonPlace>,
}

#[derive(Serialize)]
struct JsonPlace {
    file: String,
    line: Option<u32>,
    column: Option<u32>,
}

/// A diagnostic in miette's form.
#[derive(Debug)]
struct Report {
    message: String,
    code: Option<String>,
    severity: miette::Severity,
    help: Option<String>,
    source: Option<NamedSource<String>>,
    labels: Vec<LabeledSpan>,
    related: Vec<Report>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Report {}

impl miette::Diagnostic for Report {
    fn code<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        self.code
            .as_ref()
            .map(|code| Box::new(code) as Box<dyn fmt::Display>)
    }

    fn severity(&self) -> Option<miette::Severity> {
        Some(self.severity)
    }

    fn help<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        self.help
            .as_ref()
            .map(|help| Box::new(help) as Box<dyn fmt::Display>)
    }

    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        self.source
            .as_ref()
            .map(|source| source as &dyn miette::SourceCode)
    }

    fn labels(&self) -> Option<Box<dyn Iterator<Item = LabeledSpan> + '_>> {
        if self.labels.is_empty() {
            None
        } else {
            Some(Box::new(self.labels.iter().cloned()))
        }
    }

    fn related<'a>(&'a self) -> Option<Box<dyn Iterator<Item = &'a dyn miette::Diagnostic> + 'a>> {
        if self.related.is_empty() {
            None
        } else {
            Some(Box::new(
                self.related
                    .iter()
                    .map(|report| report as &dyn miette::Diagnostic),
            ))
        }
    }
}

#[cfg(test)]
mod tests;
