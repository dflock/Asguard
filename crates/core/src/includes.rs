//! The site include provider (plan v5 §4, issue #4).
//!
//! One [`SiteIncludes`] per Page parse. It is both the sandbox and the source
//! of the include graph:
//!
//! - It records every include acdc asks for, found or not, so a Page's
//!   include set includes attributes-only files and missing optional ones.
//! - It refuses any target outside the site directory, after resolving
//!   symlinks, and gives the reason in its error. acdc passes that error on in
//!   [`WarningKind::IncludeSource`], located at the include line.
//! - Remote includes are refused: v1 doesn't support them.

use std::{
    fmt, fs, io,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use acdc_parser::{
    ErrorKind, IncludeLoader, IncludeSource, IncludeSourceError, IncludeSourceErrorKind,
    IncludeSourceProvider, IncludeSourceTarget, ParseResult, Warning, WarningKind,
};

/// How the provider's error message starts when the sandbox refuses an
/// include. [`include_problems`] relies on it, because acdc passes on only
/// the error's kind and message.
pub(crate) const REFUSED: &str = "refused ";

/// What happened to one include.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Read from disk.
    Loaded,
    /// The file doesn't exist.
    NotFound,
    /// Refused by the sandbox.
    Refused(Refusal),
    /// The file exists but couldn't be read.
    Failed(String),
}

/// Why the sandbox refused an include.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The target is outside the site directory.
    OutsideSite,
    /// The target is a symlink, or is inside a symlinked directory, that
    /// points outside the site directory.
    SymlinkOutsideSite,
    /// The target is a URL.
    Remote,
    /// A kind of target this version of Asguard doesn't know.
    Unsupported,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutsideSite => "it is outside the site directory",
            Self::SymlinkOutsideSite => "it is a symlink to a file outside the site directory",
            Self::Remote => "remote includes aren't supported",
            Self::Unsupported => "this kind of include target isn't supported",
        })
    }
}

/// One include acdc asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncludeRecord {
    /// The target as acdc resolved it, relative to the including file. For a
    /// URL, the URL.
    pub requested: PathBuf,
    /// The path checked against the sandbox: symlinks resolved, and `.` and
    /// `..` removed.
    pub resolved: PathBuf,
    /// What happened.
    pub outcome: Outcome,
}

/// The include provider for one Page parse.
///
/// Clones share their records, so keep one to read [`Self::records`] after
/// passing another to acdc with [`Self::loader`].
#[derive(Clone, Debug)]
pub struct SiteIncludes {
    /// The site directory, symlinks resolved.
    root: Arc<PathBuf>,
    /// The site directory as given, made absolute, for telling a symlink
    /// apart from a path that is outside the site as written.
    given_root: Arc<PathBuf>,
    seen: Arc<Mutex<Vec<IncludeRecord>>>,
}

impl SiteIncludes {
    /// A provider that allows reads inside `site_dir`.
    ///
    /// # Errors
    ///
    /// Returns the I/O error when `site_dir` can't be resolved.
    pub fn new(site_dir: &Path) -> io::Result<Self> {
        Ok(Self {
            root: Arc::new(site_dir.canonicalize()?),
            given_root: Arc::new(normalize(&std::path::absolute(site_dir)?)),
            seen: Arc::default(),
        })
    }

    /// The site directory, with symlinks resolved.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// An include loader for acdc's parser options that uses this provider.
    #[must_use]
    pub fn loader(&self) -> IncludeLoader {
        IncludeLoader::custom(self.clone())
    }

    /// Every include acdc asked for so far, in order.
    #[must_use]
    pub fn records(&self) -> Vec<IncludeRecord> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, requested: &Path, resolved: PathBuf, outcome: Outcome) {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(IncludeRecord {
                requested: requested.to_owned(),
                resolved,
                outcome,
            });
    }

    fn open_file(&self, path: &Path) -> Result<IncludeSource, IncludeSourceError> {
        let lexical = normalize(&std::path::absolute(path).unwrap_or_else(|_| path.to_owned()));
        let resolved = resolve(path, &lexical);
        if !resolved.starts_with(&*self.root) {
            let refusal =
                if lexical.starts_with(&*self.root) || lexical.starts_with(&*self.given_root) {
                    Refusal::SymlinkOutsideSite
                } else {
                    Refusal::OutsideSite
                };
            let message = format!("{REFUSED}{}: {refusal}", resolved.display());
            self.record(path, resolved, Outcome::Refused(refusal));
            return Err(IncludeSourceError::new(
                IncludeSourceErrorKind::Unavailable,
                message,
            ));
        }
        match fs::read(&resolved) {
            Ok(bytes) => {
                self.record(path, resolved, Outcome::Loaded);
                Ok(IncludeSource::from_bytes(bytes))
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                let message = format!("{} doesn't exist", resolved.display());
                self.record(path, resolved, Outcome::NotFound);
                Err(IncludeSourceError::new(
                    IncludeSourceErrorKind::NotFound,
                    message,
                ))
            }
            Err(err) => {
                let message = format!("can't read {}: {err}", resolved.display());
                self.record(path, resolved, Outcome::Failed(err.to_string()));
                Err(IncludeSourceError::new(
                    IncludeSourceErrorKind::Unavailable,
                    message,
                ))
            }
        }
    }
}

impl IncludeSourceProvider for SiteIncludes {
    fn open(&self, target: &IncludeSourceTarget) -> Result<IncludeSource, IncludeSourceError> {
        match target {
            IncludeSourceTarget::File(path) => self.open_file(path),
            IncludeSourceTarget::Uri(uri) => {
                let path = PathBuf::from(uri);
                self.record(&path, path.clone(), Outcome::Refused(Refusal::Remote));
                Err(IncludeSourceError::new(
                    IncludeSourceErrorKind::Unsupported,
                    format!("{REFUSED}{uri}: {}", Refusal::Remote),
                ))
            }
            other => {
                let path = PathBuf::from(format!("{other:?}"));
                self.record(&path, path.clone(), Outcome::Refused(Refusal::Unsupported));
                Err(IncludeSourceError::new(
                    IncludeSourceErrorKind::Unsupported,
                    format!("{REFUSED}{other:?}: {}", Refusal::Unsupported),
                ))
            }
        }
    }
}

/// Resolve symlinks, so a link can't escape the site. A missing file is
/// resolved from its nearest existing directory, so a symlinked directory
/// can't hide it either.
fn resolve(path: &Path, lexical: &Path) -> PathBuf {
    if let Ok(resolved) = path.canonicalize() {
        return resolved;
    }
    for ancestor in lexical.ancestors().skip(1) {
        if let Ok(resolved) = ancestor.canonicalize() {
            return match lexical.strip_prefix(ancestor) {
                Ok(rest) => resolved.join(rest),
                Err(_) => resolved,
            };
        }
    }
    lexical.to_owned()
}

/// Remove `.` and `..` without touching the filesystem, so a missing file
/// can still be checked against the site directory.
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

/// An include that couldn't be read, at its include line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncludeProblem {
    /// The file with the include line, if acdc knows it, with `.` and `..`
    /// removed.
    pub file: Option<PathBuf>,
    /// 1-based line and column of the include line.
    pub line_column: Option<(u32, u32)>,
    /// The provider's reason, with the resolved path.
    pub message: String,
    /// Whether the sandbox refused it, rather than it being missing or
    /// unreadable.
    pub refused: bool,
}

impl fmt::Display for IncludeProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{}", file.display())?;
            if let Some((line, column)) = self.line_column {
                write!(f, ":{line}:{column}")?;
            }
            f.write_str(": ")?;
        }
        write!(f, "include {}", self.message)
    }
}

/// The includes in `parsed` that couldn't be read, with the provider's
/// reasons. acdc's own warning text leaves the reason out.
#[must_use]
pub fn include_problems(parsed: &ParseResult) -> Vec<IncludeProblem> {
    parsed
        .warnings()
        .iter()
        .filter_map(include_problem)
        .collect()
}

fn include_problem(warning: &Warning) -> Option<IncludeProblem> {
    let WarningKind::IncludeSource { error, .. } = &warning.kind else {
        return None;
    };
    let location = warning.location.as_ref();
    Some(IncludeProblem {
        file: location.and_then(|location| location.file.as_deref().map(normalize)),
        line_column: location.map(|location| {
            let start = &location.location.start;
            (start.line, start.column)
        }),
        message: error.to_string(),
        refused: error.to_string().starts_with(REFUSED),
    })
}

/// The `site.toml` key for the include budget.
pub const BUDGET_KEY: &str = "includes.max_total_bytes";

/// Advice for a parse that failed on an include size limit, naming the
/// `site.toml` key for the budget. `None` for any other error.
#[must_use]
pub fn include_limit_advice(error: &acdc_parser::Error) -> Option<String> {
    if error.kind() != ErrorKind::ResourceLimit {
        return None;
    }
    let message = error.to_string();
    if message.starts_with("Total selected include text") {
        Some(format!(
            "Select less text with `lines=` or `tag=`, or raise `{BUDGET_KEY}` in site.toml."
        ))
    } else if message.starts_with("Selected include text") {
        Some(
            "Select less text with `lines=` or `tag=`, or split the file. One include can select at most 10 MiB.".to_owned(),
        )
    } else {
        None
    }
}
