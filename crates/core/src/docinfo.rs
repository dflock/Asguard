//! Docinfo: HTML for the head, after `<body>` and before `</body>` (plan v5
//! §4 "Head and footer content", issue #9).
//!
//! Embedded output has no head, so acdc never reads docinfo for it, and
//! Asguard reads the files itself, as Asciidoctor names them. `:docinfo:`
//! picks the files: `shared` (Asguard's default) reads `docinfo.html`,
//! `docinfo-header.html` and `docinfo-footer.html` from the site's `docinfo/`
//! folder. `private` reads `<docname>-docinfo.html` and the rest from the
//! Page's own folder. `shared-head`, `private-footer` and the other four pick
//! one file each, and a comma-separated list combines them. Private content
//! comes before shared, as in Asciidoctor. `:docinfosubs:` is `attributes`
//! (the default) or empty: attribute references are replaced with the values
//! at the end of the Page's header.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use acdc_parser::ast::{DocumentAttributesRef, DocumentRef};
use serde::Serialize;

use crate::{
    diagnostics::{Diagnostic, Severity},
    meta::locate_entry,
    parse::DOCINFO_DIR,
};

/// A Page's docinfo, for its layout. Each part is empty when there's none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Docinfo {
    /// For the end of `<head>`.
    pub head: String,
    /// For just after `<body>`.
    pub header: String,
    /// For just before `</body>`.
    pub footer: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Private,
    Shared,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Position {
    Head,
    Header,
    Footer,
}

impl Position {
    const ALL: [Self; 3] = [Self::Head, Self::Header, Self::Footer];

    fn suffix(self) -> &'static str {
        match self {
            Self::Head => "",
            Self::Header => "-header",
            Self::Footer => "-footer",
        }
    }
}

/// Read the docinfo of `doc`, the parse of the Page at `page`, whose text is
/// `source`. Docinfo files must be inside `site_dir`, symlinks resolved.
#[must_use]
pub fn docinfo(
    doc: DocumentRef<'_>,
    page: &Path,
    source: &str,
    site_dir: &Path,
) -> (Docinfo, Vec<Diagnostic>) {
    let attributes = doc.attributes();
    let mut diagnostics = Vec::new();
    let wanted = wanted(attributes, page, source, &mut diagnostics);
    if wanted.is_empty() {
        return (Docinfo::default(), diagnostics);
    }
    let passes = passes(attributes, page, source, &mut diagnostics);
    let root = site_dir
        .canonicalize()
        .unwrap_or_else(|_| site_dir.to_owned());
    let docname = page.file_stem().map(|stem| stem.to_string_lossy());
    let mut read = |scope: Scope, position: Position| -> Option<String> {
        let path = match scope {
            Scope::Shared => site_dir
                .join(DOCINFO_DIR)
                .join(format!("docinfo{}.html", position.suffix())),
            Scope::Private => page.with_file_name(format!(
                "{}-docinfo{}.html",
                docname.as_deref()?,
                position.suffix()
            )),
        };
        let text = read_inside(&path, &root, &mut diagnostics)?;
        let mut text = text;
        for _ in 0..passes {
            text = attributes.substitute_attributes(&text).into_owned();
        }
        (!text.trim().is_empty()).then_some(text)
    };
    let mut parts = Position::ALL.map(|position| {
        [Scope::Private, Scope::Shared]
            .into_iter()
            .filter(|scope| wanted.contains(&(*scope, position)))
            .filter_map(|scope| read(scope, position))
            .collect::<Vec<_>>()
            .join("\n")
    });
    let docinfo = Docinfo {
        head: std::mem::take(&mut parts[0]),
        header: std::mem::take(&mut parts[1]),
        footer: std::mem::take(&mut parts[2]),
    };
    (docinfo, diagnostics)
}

/// The files `:docinfo:` asks for. Set with no value, it means `private`, as
/// in Asciidoctor.
fn wanted(
    attributes: DocumentAttributesRef<'_>,
    page: &Path,
    source: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<(Scope, Position)> {
    let Some(value) = attributes.get("docinfo") else {
        return Vec::new();
    };
    let value = match value.as_str() {
        Some(text) if !text.trim().is_empty() => text,
        Some(_) => "private",
        None if value.is_presence() => "private",
        None => return Vec::new(),
    };
    let mut wanted = Vec::new();
    for token in value.split(',').map(str::trim) {
        let (scopes, positions): (&[Scope], &[Position]) = match token {
            "shared" => (&[Scope::Shared], &Position::ALL),
            "private" => (&[Scope::Private], &Position::ALL),
            "shared-head" => (&[Scope::Shared], &[Position::Head]),
            "shared-header" => (&[Scope::Shared], &[Position::Header]),
            "shared-footer" => (&[Scope::Shared], &[Position::Footer]),
            "private-head" => (&[Scope::Private], &[Position::Head]),
            "private-header" => (&[Scope::Private], &[Position::Header]),
            "private-footer" => (&[Scope::Private], &[Position::Footer]),
            _ => {
                diagnostics.push(locate_entry(
                    Diagnostic::new(
                        Severity::Warning,
                        "docinfo-value",
                        format!("`docinfo` has an unknown value `{token}`, which is ignored"),
                    )
                    .with_advice(
                        "Use `shared`, `private`, or one of `shared-head`, `shared-header`, `shared-footer`, `private-head`, `private-header` and `private-footer`, separated by commas.",
                    ),
                    page,
                    source,
                    "docinfo",
                ));
                continue;
            }
        };
        for scope in scopes {
            for position in positions {
                wanted.push((*scope, *position));
            }
        }
    }
    wanted
}

/// How many times to replace attribute references: once per `attributes` in
/// `:docinfosubs:`, and once when it isn't set.
fn passes(
    attributes: DocumentAttributesRef<'_>,
    page: &Path,
    source: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> usize {
    let Some(value) = attributes.get("docinfosubs").and_then(|value| value.text()) else {
        return 1;
    };
    let mut passes = 0;
    for token in value.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if token == "attributes" {
            passes += 1;
        } else {
            diagnostics.push(locate_entry(
                Diagnostic::new(
                    Severity::Warning,
                    "docinfo-subs",
                    format!("`docinfosubs` has `{token}`, which docinfo doesn't support"),
                )
                .with_advice("Use `attributes`, or leave `docinfosubs` empty for none."),
                page,
                source,
                "docinfosubs",
            ));
        }
    }
    passes
}

/// The text of `path`, or `None` when it doesn't exist. A file outside
/// `root` (through a symlink) is an error, and one that can't be read is a
/// warning.
fn read_inside(path: &Path, root: &Path, diagnostics: &mut Vec<Diagnostic>) -> Option<String> {
    let at = |diagnostic: Diagnostic| {
        let mut diagnostic = diagnostic;
        diagnostic.place = Some(crate::diagnostics::Place {
            file: PathBuf::from(path),
            line: None,
            column: None,
        });
        diagnostic
    };
    let unreadable = |err: &io::Error| {
        at(Diagnostic::new(
            Severity::Warning,
            "docinfo-unreadable",
            format!("can't read this docinfo file: {err}"),
        ))
    };
    let real = match path.canonicalize() {
        Ok(real) => real,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return None,
        Err(err) => {
            diagnostics.push(unreadable(&err));
            return None;
        }
    };
    if !real.starts_with(root) {
        diagnostics.push(at(Diagnostic::new(
            Severity::Error,
            "docinfo-outside",
            "this docinfo file is a symlink to a file outside the site directory, so it isn't read",
        )));
        return None;
    }
    match fs::read_to_string(&real) {
        Ok(text) => Some(text),
        Err(err) => {
            diagnostics.push(unreadable(&err));
            None
        }
    }
}
