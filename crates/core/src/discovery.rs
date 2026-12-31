//! Discovery: what each file in the Content Folder is (plan v5 §3 step 1,
//! issue #5).
//!
//! First match wins:
//!
//! 1. Ignored: matches an `ignore` pattern, ends with `~`, or (outside a
//!    Static folder) starts with `.` or is in a folder that does.
//! 2. Static File: in a Static folder (`static/` or a `static` pattern).
//! 3. Partial: a Page's private docinfo, `<docname>-docinfo.html`,
//!    `<docname>-docinfo-header.html` or `<docname>-docinfo-footer.html`.
//! 4. Site File: `_attributes.adoc` or `nav.adoc`.
//! 5. Partial: an AsciiDoc file whose name, or a folder above it, starts with
//!    `_`, or that's in a Partial folder (`partials/` or a `partials`
//!    pattern).
//! 6. Page: any other AsciiDoc file.
//! 7. Static File: any other file.

use std::{
    fmt, fs, io,
    path::{Component, Path, PathBuf},
};

use globset::{GlobBuilder, GlobMatcher};
use serde::Serialize;
use walkdir::WalkDir;

use crate::{
    config::SiteConfig,
    diagnostics::{Diagnostic, Place, Severity},
};

/// The Static folder every site has.
pub const STATIC_FOLDER: &str = "static";
/// The Partial folder every site has.
pub const PARTIAL_FOLDER: &str = "partials";
/// Site Files, by name.
pub const SITE_FILES: &[&str] = &["_attributes.adoc", "nav.adoc"];
/// AsciiDoc file extensions.
pub const ASCIIDOC_EXTENSIONS: &[&str] = &["adoc", "asciidoc"];

/// What a file in the Content Folder is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// An AsciiDoc file that produces an output URL.
    Page,
    /// An include-only AsciiDoc file.
    Partial,
    /// An AsciiDoc file that configures the site.
    SiteFile,
    /// A file published as it is.
    StaticFile,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Page => "page",
            Self::Partial => "partial",
            Self::SiteFile => "site-file",
            Self::StaticFile => "static-file",
        })
    }
}

/// One file in the Content Folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    /// The path from the Content Folder, such as `posts/tech/x.adoc`.
    pub path: PathBuf,
    pub kind: Kind,
}

/// The files of a site, in path order.
#[derive(Debug, Default)]
pub struct Discovery {
    /// The Content Folder, as given (the Site Directory joined with
    /// `content`).
    pub content_dir: PathBuf,
    /// Every file that isn't ignored, sorted by path.
    pub files: Vec<SourceFile>,
    /// Ignored files and folders, sorted by path. A folder stands for
    /// everything in it.
    pub ignored: Vec<PathBuf>,
    /// Problems found while walking.
    pub diagnostics: Vec<Diagnostic>,
}

impl Discovery {
    /// The files of one kind, in path order.
    pub fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &SourceFile> {
        self.files.iter().filter(move |file| file.kind == kind)
    }
}

/// A pattern for `ignore`, `static` and `partials` in `site.toml`, matched
/// like a `.gitignore` line against paths from the Content Folder:
///
/// - Without a `/`, it matches a file or folder name at any depth: `stats`,
///   `*.py`.
/// - With a `/`, it matches the path from the Content Folder: `pages/old/*`.
///   A leading `/` changes nothing.
/// - A trailing `/` matches folders only.
/// - `*` and `?` don't match `/`; `**` matches any number of folders.
/// - A pattern that matches a folder matches everything in it.
#[derive(Clone, Debug)]
pub struct Pattern {
    text: String,
    glob: GlobMatcher,
    anchored: bool,
    folders_only: bool,
}

impl Pattern {
    /// Compile `text`.
    ///
    /// # Errors
    ///
    /// Returns what's wrong with the pattern.
    pub fn new(text: &str) -> Result<Self, String> {
        let trimmed = text.trim();
        let (body, folders_only) = match trimmed.strip_suffix('/') {
            Some(body) => (body, true),
            None => (trimmed, false),
        };
        let anchored = body.contains('/');
        let body = body.strip_prefix('/').unwrap_or(body);
        if body.is_empty() {
            return Err(format!("`{text}` is an empty pattern"));
        }
        if body.split('/').any(|part| part == "..") {
            return Err(format!("`{text}` can't go above the Content Folder"));
        }
        let glob = GlobBuilder::new(body)
            .literal_separator(true)
            .backslash_escape(true)
            .build()
            .map_err(|err| format!("`{text}` isn't a valid pattern: {}", err.kind()))?;
        Ok(Self {
            text: text.to_owned(),
            glob: glob.compile_matcher(),
            anchored,
            folders_only,
        })
    }

    /// The pattern as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether the pattern matches `path` (from the Content Folder) itself,
    /// not counting the folders above it.
    fn matches_entry(&self, path: &Path, is_folder: bool) -> bool {
        if self.folders_only && !is_folder {
            return false;
        }
        if self.anchored {
            self.glob.is_match(path)
        } else {
            path.file_name()
                .is_some_and(|name| self.glob.is_match(Path::new(name)))
        }
    }
}

/// Compiled patterns, each remembering whether it matched anything.
struct Patterns {
    patterns: Vec<(Pattern, bool)>,
}

impl Patterns {
    fn new(texts: &[String]) -> Result<Self, String> {
        Ok(Self {
            patterns: texts
                .iter()
                .map(|text| Pattern::new(text).map(|pattern| (pattern, false)))
                .collect::<Result<_, _>>()?,
        })
    }

    fn matches(&mut self, path: &Path, is_folder: bool) -> bool {
        let mut any = false;
        for (pattern, used) in &mut self.patterns {
            if pattern.matches_entry(path, is_folder) {
                *used = true;
                any = true;
            }
        }
        any
    }

    fn unused(&self) -> impl Iterator<Item = &str> {
        self.patterns
            .iter()
            .filter(|(_, used)| !used)
            .map(|(pattern, _)| pattern.as_str())
    }
}

/// What the folders above an entry make it.
#[derive(Clone, Copy, Default)]
struct Inherited {
    static_folder: bool,
    partial_folder: bool,
    underscore: bool,
}

/// Walk the Content Folder of `site`, whose Site Directory is `site_dir`.
///
/// # Errors
///
/// Returns the error when the Content Folder can't be read, or a pattern in
/// `site` is invalid (`config::load` checks them, so only a hand-built
/// [`SiteConfig`] can have one).
pub fn discover(site: &SiteConfig, site_dir: &Path) -> io::Result<Discovery> {
    let content_dir = site_dir.join(&site.content);
    let invalid = |message| io::Error::new(io::ErrorKind::InvalidInput, message);
    let mut ignore = Patterns::new(&site.ignore).map_err(invalid)?;
    let mut statics = Patterns::new(&site.static_folders).map_err(invalid)?;
    let mut partials = Patterns::new(&site.partials).map_err(invalid)?;
    fs::read_dir(&content_dir)?;
    let site_root = site_dir.canonicalize()?;

    let mut discovery = Discovery {
        content_dir: content_dir.clone(),
        ..Discovery::default()
    };
    // The inherited state of each folder on the path to the current entry,
    // by depth.
    let mut stack: Vec<Inherited> = vec![Inherited::default()];
    let mut walk = WalkDir::new(&content_dir)
        .follow_links(false)
        .sort_by_file_name()
        .min_depth(1)
        .into_iter();
    while let Some(entry) = walk.next() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                discovery.diagnostics.push(unreadable(&err));
                continue;
            }
        };
        let Ok(relative) = entry.path().strip_prefix(&content_dir) else {
            continue;
        };
        let relative = relative.to_path_buf();
        stack.truncate(entry.depth());
        let above = stack.last().copied().unwrap_or_default();
        let name = entry.file_name().to_string_lossy().into_owned();

        let is_folder = if entry.path_is_symlink() {
            if let Some(problem) = symlink_problem(entry.path(), &site_root, "content-symlink") {
                discovery.diagnostics.push(problem);
                continue;
            }
            false
        } else {
            entry.file_type().is_dir()
        };

        let static_folder = above.static_folder
            || statics.matches(&relative, is_folder)
            || (is_folder && entry.depth() == 1 && name == STATIC_FOLDER);
        let ignored = ignore.matches(&relative, is_folder)
            || name.ends_with('~')
            || (!static_folder && name.starts_with('.'));
        if ignored {
            discovery.ignored.push(relative);
            if is_folder {
                walk.skip_current_dir();
            }
            continue;
        }

        let here = Inherited {
            static_folder,
            partial_folder: above.partial_folder
                || partials.matches(&relative, is_folder)
                || (is_folder && name == PARTIAL_FOLDER),
            underscore: above.underscore || name.starts_with('_'),
        };
        if is_folder {
            stack.push(here);
            continue;
        }
        let kind = classify(here, &relative, &name);
        discovery.files.push(SourceFile {
            path: relative,
            kind,
        });
    }

    for (setting, patterns) in [
        ("ignore", &ignore),
        ("static", &statics),
        ("partials", &partials),
    ] {
        for pattern in patterns.unused() {
            discovery.diagnostics.push(Diagnostic::new(
                Severity::Warning,
                "unused-pattern",
                format!("`{setting}` pattern `{pattern}` matches nothing in the Content Folder"),
            ));
        }
    }
    discovery.files.sort_by(|a, b| a.path.cmp(&b.path));
    discovery.ignored.sort();
    Ok(discovery)
}

/// Rules 2 to 6 for a file that isn't ignored.
fn classify(here: Inherited, path: &Path, name: &str) -> Kind {
    if here.static_folder {
        Kind::StaticFile
    } else if is_private_docinfo(name) {
        Kind::Partial
    } else if !is_asciidoc(path) {
        Kind::StaticFile
    } else if SITE_FILES.contains(&name) {
        Kind::SiteFile
    } else if here.underscore || here.partial_folder {
        Kind::Partial
    } else {
        Kind::Page
    }
}

/// `<docname>-docinfo.html` and its `-header` and `-footer` forms, which a
/// Page with `:docinfo: private` reads (see `crate::docinfo`).
fn is_private_docinfo(name: &str) -> bool {
    [
        "-docinfo.html",
        "-docinfo-header.html",
        "-docinfo-footer.html",
    ]
    .iter()
    .any(|suffix| {
        name.strip_suffix(suffix)
            .is_some_and(|stem| !stem.is_empty())
    })
}

/// The folder in a Theme that holds its Assets.
pub const THEME_ASSETS_DIR: &str = "static";

/// A Theme's Assets: every file in its `static/` folder, as paths from that
/// folder, sorted. The build copies them to `theme/` in the Output Folder.
///
/// Symlinks follow the Content Folder's rules: one to a file inside the Site
/// Directory is the file, and others are skipped with a `theme-symlink`
/// warning. A theme without `static/` has no Assets.
///
/// # Errors
///
/// Returns the I/O error when the Site Directory can't be resolved.
pub fn theme_assets(
    site: &SiteConfig,
    site_dir: &Path,
) -> io::Result<(Vec<PathBuf>, Vec<Diagnostic>)> {
    let mut assets = Vec::new();
    let mut diagnostics = Vec::new();
    let Some(theme) = &site.theme else {
        return Ok((assets, diagnostics));
    };
    let folder = site_dir.join(theme).join(THEME_ASSETS_DIR);
    if !folder.is_dir() {
        return Ok((assets, diagnostics));
    }
    let site_root = site_dir.canonicalize()?;
    if folder.is_symlink()
        && let Some(problem) = symlink_problem(&folder, &site_root, "theme-symlink")
    {
        diagnostics.push(problem);
        return Ok((assets, diagnostics));
    }
    for entry in WalkDir::new(&folder)
        .follow_links(false)
        .sort_by_file_name()
        .min_depth(1)
    {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                let mut diagnostic = unreadable(&err);
                "theme-unreadable".clone_into(&mut diagnostic.code);
                diagnostic.message = format!("can't read part of the Theme's Assets: {err}");
                diagnostics.push(diagnostic);
                continue;
            }
        };
        if entry.path_is_symlink() {
            if let Some(problem) = symlink_problem(entry.path(), &site_root, "theme-symlink") {
                diagnostics.push(problem);
                continue;
            }
        } else if !entry.file_type().is_file() {
            continue;
        }
        if let Ok(relative) = entry.path().strip_prefix(&folder) {
            assets.push(relative.to_path_buf());
        }
    }
    Ok((assets, diagnostics))
}

fn unreadable(err: &walkdir::Error) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(
        Severity::Error,
        "content-unreadable",
        format!("can't read part of the Content Folder: {err}"),
    );
    diagnostic.place = err.path().map(|file| Place {
        file: file.to_path_buf(),
        line: None,
        column: None,
    });
    diagnostic
}

/// Why the symlink at `path` is skipped, unless it points to a file inside
/// the Site Directory.
fn symlink_problem(path: &Path, site_root: &Path, code: &str) -> Option<Diagnostic> {
    let warning = |message: String| at(Diagnostic::new(Severity::Warning, code, message), path);
    match symlink_target(path, site_root) {
        Err(message) => Some(warning(message)),
        Ok(metadata) if metadata.is_dir() => Some(
            warning("a symlink to a folder isn't followed".to_owned())
                .with_advice("Link the files inside it instead, or move the folder here."),
        ),
        Ok(_) => None,
    }
}

fn is_asciidoc(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ASCIIDOC_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

/// The metadata of a symlink's target, if it's inside the Site Directory.
fn symlink_target(path: &Path, site_root: &Path) -> Result<fs::Metadata, String> {
    let target = path
        .canonicalize()
        .map_err(|err| format!("the symlink's target can't be read: {err}"))?;
    if !target.starts_with(site_root) {
        return Err("the symlink points outside the Site Directory, so it's skipped".to_owned());
    }
    fs::metadata(&target).map_err(|err| format!("the symlink's target can't be read: {err}"))
}

fn at(mut diagnostic: Diagnostic, path: &Path) -> Diagnostic {
    diagnostic.place = Some(Place {
        file: path.to_path_buf(),
        line: None,
        column: None,
    });
    diagnostic
}

/// `path` with `/` separators, whatever the platform.
#[must_use]
pub fn slash_path(path: &Path) -> String {
    path.components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}
