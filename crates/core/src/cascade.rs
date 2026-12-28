//! The attribute cascade (plan v5 §4 "Layered attributes", issue #8).
//!
//! From weakest to strongest:
//!
//! 1. `site.toml` `[attributes]`;
//! 2. `_attributes.adoc` in the Content Folder, then in each folder down to
//!    the Page's own;
//! 3. soft-set CLI `-a name=value@`;
//! 4. the Page's header;
//! 5. Profile attributes, then CLI `-a`, then Asguard's own.
//!
//! Layers 1 to 3 are defaults, which the header can replace. Layer 5 is
//! locked. Each `_attributes.adoc` is parsed once, with the layers above it
//! in effect, so its values can refer to theirs.

use std::{
    collections::HashMap,
    fs, io,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use acdc_parser::{
    DocumentAttributeAssignment, DocumentAttributeValue, Options, OptionsBuilder, Substitution,
    ast::{BlockKind, DocumentRef},
};

use crate::{
    config::{Attribute, RESERVED_ATTRIBUTES, SiteConfig},
    diagnostics::{self, Diagnostic, IncludeTree, Severity},
    includes::SiteIncludes,
    meta,
    parse::{parser_options, value_of},
};

/// The name of a folder's attribute file.
pub const FOLDER_ATTRIBUTES: &str = "_attributes.adoc";

/// Attributes in the order they were assigned, later ones winning.
pub type Attributes = Vec<(String, Attribute)>;

/// The folder layers of a site, each parsed once.
pub struct Cascade {
    site_dir: PathBuf,
    content_dir: PathBuf,
    options: Options,
    soft: Arc<Attributes>,
    folders: Mutex<HashMap<PathBuf, Arc<Attributes>>>,
    diagnostics: Mutex<Vec<Diagnostic>>,
}

/// The attributes one Page gets on top of the site's parser options.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageAttributes {
    /// From the `_attributes.adoc` files above the Page. The header can
    /// replace them.
    pub defaults: Arc<Attributes>,
    /// Soft-set CLI attributes, which win over `defaults`. The header can
    /// replace them.
    pub soft: Arc<Attributes>,
    /// Asguard's `page-*` attributes. The header can't replace them.
    pub locked: Attributes,
}

impl PageAttributes {
    /// Add these attributes to a Page's parser options.
    #[must_use]
    pub fn apply(&self, mut options: OptionsBuilder) -> OptionsBuilder {
        for (name, value) in self.defaults.iter().chain(self.soft.iter()) {
            options = options.with_default_attribute(name.as_str(), value_of(value));
        }
        for (name, value) in &self.locked {
            options = options.with_attribute(name.as_str(), value_of(value));
        }
        options
    }
}

impl Cascade {
    /// The cascade for `site`, whose Site Directory is `site_dir`.
    ///
    /// # Errors
    ///
    /// Returns acdc's error when the site's parser options are invalid.
    pub fn new(site: &SiteConfig, site_dir: &Path) -> Result<Self, acdc_parser::Error> {
        Ok(Self {
            site_dir: site_dir.to_path_buf(),
            content_dir: site_dir.join(&site.content),
            options: parser_options(site).build()?,
            soft: Arc::new(
                site.soft_attributes
                    .iter()
                    .map(|(name, value)| (name.clone(), value.clone()))
                    .collect(),
            ),
            folders: Mutex::new(HashMap::new()),
            diagnostics: Mutex::new(Vec::new()),
        })
    }

    /// The attributes for the Page at `page`, a path in the Content Folder.
    /// A path outside it gets no folder layers.
    #[must_use]
    pub fn page(&self, page: &Path) -> PageAttributes {
        let relative = page.strip_prefix(&self.content_dir).unwrap_or(page);
        let mut folder = self.content_dir.clone();
        let mut defaults = self.folder(&folder, Arc::new(Vec::new()));
        if let Some(parent) = relative.parent() {
            for part in parent.components() {
                if let Component::Normal(name) = part {
                    folder.push(name);
                    defaults = self.folder(&folder, defaults);
                }
            }
        }
        PageAttributes {
            defaults,
            soft: self.soft.clone(),
            locked: vec![(
                "page-relative-src-path".to_owned(),
                Attribute::Set(slash_path(relative)),
            )],
        }
    }

    /// Problems found in `_attributes.adoc` files so far, each reported once.
    #[must_use]
    pub fn take_diagnostics(&self) -> Vec<Diagnostic> {
        std::mem::take(
            &mut *self
                .diagnostics
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// The defaults in effect in `folder`: `inherited`, then its own file.
    fn folder(&self, folder: &Path, inherited: Arc<Attributes>) -> Arc<Attributes> {
        let cached = self
            .folders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(folder)
            .cloned();
        if let Some(cached) = cached {
            return cached;
        }
        // Parse without the lock held. Two threads may parse the same file;
        // the first result is kept, and only its diagnostics are reported.
        let (attributes, diagnostics) = self.read(&folder.join(FOLDER_ATTRIBUTES), &inherited);
        let mut folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(existing) = folders.get(folder) {
            return existing.clone();
        }
        let attributes = attributes.map_or(inherited, Arc::new);
        folders.insert(folder.to_path_buf(), attributes.clone());
        drop(folders);
        self.diagnostics
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(diagnostics);
        attributes
    }

    /// `inherited` with the assignments in `file` added, or `None` when there
    /// is no such file.
    fn read(&self, file: &Path, inherited: &Attributes) -> (Option<Attributes>, Vec<Diagnostic>) {
        let source = match fs::read_to_string(file) {
            Ok(source) => source,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return (None, Vec::new()),
            Err(err) => {
                let diagnostic = Diagnostic::new(
                    Severity::Error,
                    "folder-attributes-unreadable",
                    format!("can't read `{FOLDER_ATTRIBUTES}`: {err}"),
                );
                return (None, vec![at_file(diagnostic, file)]);
            }
        };
        let Ok(includes) = SiteIncludes::new(&self.site_dir) else {
            return (None, Vec::new());
        };
        let mut options = self.options.clone().into_builder();
        for (name, value) in inherited {
            options = options.with_default_attribute(name.as_str(), value_of(value));
        }
        let options = match options
            .with_include_loader(includes.loader())
            .with_base_dir(file.parent().unwrap_or(file))
            .build()
        {
            Ok(options) => options,
            Err(err) => {
                let diagnostic = Diagnostic::new(
                    Severity::Error,
                    "folder-attributes-invalid",
                    format!("an attribute above `{FOLDER_ATTRIBUTES}` is invalid: {err}"),
                );
                return (None, vec![at_file(diagnostic, file)]);
            }
        };
        let parsed = acdc_parser::parse(&source, &options);
        let tree = IncludeTree::new(file, &includes);
        let parsed = match parsed {
            Ok(parsed) => parsed,
            Err(err) => return (None, vec![Diagnostic::from_parse_error(&err, &tree)]),
        };
        let mut problems = diagnostics::diagnostics(&parsed, &tree);
        let mut attributes = inherited.clone();
        for (name, assignment, markup) in assignments(parsed.document()) {
            if RESERVED_ATTRIBUTES.contains(&name.to_lowercase().as_str()) {
                problems.push(meta::located(
                    Diagnostic::new(
                        Severity::Warning,
                        "reserved-attribute",
                        format!("attribute `{name}` is set by Asguard; this entry is ignored"),
                    ),
                    file,
                    &source,
                    &name,
                ));
                continue;
            }
            if markup {
                problems.push(meta::located(
                    Diagnostic::new(
                        Severity::Warning,
                        "folder-attribute-markup",
                        format!("`{name}` has a `<`, `>` or `&`, which Pages will insert as it is, as HTML"),
                    )
                    .with_advice(
                        "Write `&lt;`, `&gt;` and `&amp;` to show the characters, or `pass:[...]` to mean HTML. An entry in a Page's header doesn't need this.",
                    ),
                    file,
                    &source,
                    &name,
                ));
            }
            attributes.retain(|(existing, _)| !existing.eq_ignore_ascii_case(&name));
            attributes.push((name, assignment));
        }
        if let Some(line) = first_content_line(parsed.document()) {
            problems.push(
                Diagnostic::new(
                    Severity::Warning,
                    "folder-attributes-content",
                    format!("`{FOLDER_ATTRIBUTES}` holds only attribute entries; this is ignored"),
                )
                .with_advice("Move the content into a Page or a Partial.")
                .at(file, line, 1),
            );
        }
        (Some(attributes), problems)
    }
}

/// The file's own assignments, in order: the header's, then the attribute
/// entries after it. A file of attribute entries separated by blank lines is
/// a short header followed by body entries, and they all count.
/// Each comes with whether its value has markup (see [`has_markup`]).
fn assignments(doc: DocumentRef<'_>) -> Vec<(String, Attribute, bool)> {
    let header = doc.attributes();
    let mut assignments: Vec<(String, Attribute, bool)> = header
        .assignments()
        .filter(|(name, _)| header.has_document_assignment(name))
        .map(|(name, assignment)| entry(name, assignment))
        .collect();
    // The header snapshot keeps no order; sort it so results are stable.
    assignments.sort_by(|(a, ..), (b, ..)| a.cmp(b));
    assignments.extend(doc.blocks().filter_map(|block| match block.kind() {
        BlockKind::DocumentAttribute(item) => Some(entry(item.name(), item.assignment())),
        _ => None,
    }));
    assignments
}

fn entry(name: &str, assignment: &DocumentAttributeAssignment<'_>) -> (String, Attribute, bool) {
    match assignment {
        DocumentAttributeAssignment::Set(value) => (
            name.to_owned(),
            Attribute::Set(text(value)),
            has_markup(value),
        ),
        DocumentAttributeAssignment::Unset => (name.to_owned(), Attribute::Unset, false),
    }
}

/// The value's text, as acdc keeps it for a document entry: unescaped.
///
/// acdc inserts a caller-supplied value as it is, like Asciidoctor does with
/// `-a`. That's right for URLs and `pass:[...]` parts, but `<`, `>` and `&`
/// go into prose as HTML, where a document entry's would be escaped. acdc
/// can't take a value that keeps its parts, so those values get a warning
/// (`upstream-issues/14-parser-defaults-as-entries.md`).
fn text(value: &DocumentAttributeValue<'_>) -> String {
    value.text().unwrap_or_default().to_owned()
}

/// Whether the value has a `<`, `>` or `&` that a document entry would
/// escape. A URL's `&` is fine: acdc escapes link targets itself.
fn has_markup(value: &DocumentAttributeValue<'_>) -> bool {
    let url = value
        .text()
        .is_some_and(|text| text.starts_with("https://") || text.starts_with("http://"));
    value.parts().any(|part| {
        let text = part.text();
        part.substitutions()
            .any(|substitution| substitution == Substitution::SpecialChars)
            && (text.contains(['<', '>']) || (!url && has_bare_ampersand(text)))
    })
}

/// Whether `text` has an `&` that doesn't start a character reference such
/// as `&amp;`, `&#169;` or `&#xA9;`.
fn has_bare_ampersand(text: &str) -> bool {
    text.match_indices('&').any(|(index, _)| {
        let rest = &text[index + 1..];
        let Some(end) = rest.find(';') else {
            return true;
        };
        let name = &rest[..end];
        let reference = match name.strip_prefix('#') {
            Some(number) => match number.strip_prefix(['x', 'X']) {
                Some(hex) => !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()),
                None => !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()),
            },
            None => !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()),
        };
        !reference
    })
}

/// The line of the first block that isn't an attribute entry or a comment.
fn first_content_line(doc: DocumentRef<'_>) -> Option<u32> {
    if doc.header().is_some() {
        return doc
            .header_location()
            .map(|location| location.start().line());
    }
    doc.blocks()
        .find(|block| {
            !matches!(
                block.kind(),
                BlockKind::DocumentAttribute(_)
                    | BlockKind::Comment(_)
                    | BlockKind::DelimitedComment(_)
            )
        })
        .map(|block| block.location().start().line())
}

fn at_file(mut diagnostic: Diagnostic, file: &Path) -> Diagnostic {
    diagnostic.place = Some(diagnostics::Place {
        file: file.to_path_buf(),
        line: None,
        column: None,
    });
    diagnostic
}

/// A relative path with `/` separators, whatever the platform.
fn slash_path(path: &Path) -> String {
    path.components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}
