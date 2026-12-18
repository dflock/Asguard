//! The site include provider sketched in the plan: one `IncludeSourceProvider`
//! that records every include read, confines reads to the site root (after
//! resolving symlinks), and loads the bytes.

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
};

use acdc_parser::{
    IncludeSource, IncludeSourceError, IncludeSourceErrorKind, IncludeSourceProvider,
    IncludeSourceTarget,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Loaded,
    NotFound,
    Denied,
    Unsupported,
    Failed,
}

#[derive(Clone, Debug)]
pub struct IncludeRecord {
    /// The target as the parser resolved it, before symlink resolution.
    pub requested: PathBuf,
    /// The path actually checked against the sandbox.
    pub resolved: PathBuf,
    pub outcome: Outcome,
}

/// One instance per page parse, so `records()` is that page's include set.
#[derive(Clone)]
pub struct SiteIncludes {
    root: Arc<PathBuf>,
    seen: Arc<Mutex<Vec<IncludeRecord>>>,
}

impl SiteIncludes {
    pub fn new(root: &Path) -> io::Result<Self> {
        Ok(Self {
            root: Arc::new(root.canonicalize()?),
            seen: Arc::default(),
        })
    }

    pub fn records(&self) -> Vec<IncludeRecord> {
        self.seen.lock().expect("include record lock").clone()
    }

    fn record(&self, requested: &Path, resolved: &Path, outcome: Outcome) {
        self.seen
            .lock()
            .expect("include record lock")
            .push(IncludeRecord {
                requested: requested.to_path_buf(),
                resolved: resolved.to_path_buf(),
                outcome,
            });
    }
}

/// Lexically remove `.` and `..` for paths that don't exist (and so can't be
/// canonicalized), so a missing file can still be checked against the root.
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

impl IncludeSourceProvider for SiteIncludes {
    fn open(&self, target: &IncludeSourceTarget) -> Result<IncludeSource, IncludeSourceError> {
        match target {
            IncludeSourceTarget::File(path) => {
                // Resolve symlinks when the file exists, so a link can't escape.
                let resolved = path.canonicalize().unwrap_or_else(|_| normalize(path));
                if !resolved.starts_with(&*self.root) {
                    self.record(path, &resolved, Outcome::Denied);
                    return Err(IncludeSourceError::new(
                        IncludeSourceErrorKind::Unavailable,
                        format!("include outside the site root: {}", path.display()),
                    ));
                }
                match fs::read(&resolved) {
                    Ok(bytes) => {
                        self.record(path, &resolved, Outcome::Loaded);
                        Ok(IncludeSource::from_bytes(bytes))
                    }
                    Err(err) if err.kind() == io::ErrorKind::NotFound => {
                        self.record(path, &resolved, Outcome::NotFound);
                        Err(IncludeSourceError::new(
                            IncludeSourceErrorKind::NotFound,
                            err.to_string(),
                        ))
                    }
                    Err(err) => {
                        self.record(path, &resolved, Outcome::Failed);
                        Err(IncludeSourceError::new(
                            IncludeSourceErrorKind::Unavailable,
                            err.to_string(),
                        ))
                    }
                }
            }
            IncludeSourceTarget::Uri(uri) => {
                let path = PathBuf::from(uri);
                self.record(&path, &path, Outcome::Unsupported);
                Err(IncludeSourceError::new(
                    IncludeSourceErrorKind::Unsupported,
                    "remote includes are disabled",
                ))
            }
            other => {
                let path = PathBuf::from(format!("{other:?}"));
                self.record(&path, &path, Outcome::Unsupported);
                Err(IncludeSourceError::new(
                    IncludeSourceErrorKind::Unsupported,
                    "unknown include target kind",
                ))
            }
        }
    }
}
