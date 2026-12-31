//! Layouts: MiniJinja templates that wrap a Page's HTML (plan v5 §5,
//! issue #9).
//!
//! A Page names its layout with `:page-layout:`, and gets `page` without one.
//! Layout `review` is the template `review.html.jinja`, `review.html` or
//! `review.jinja`, tried in that order, so a theme can use whichever its
//! author's editor likes, and Pelican themes keep their file names. A folder
//! with more than one of them gets a `duplicate-layout` warning. Templates
//! are looked up in the site's `templates/`, then the Theme's `templates/`,
//! and the first folder with any of them wins. Templates that `extends`,
//! `include` or `import` other templates name the exact file, which is
//! looked up in the same folders. When neither
//! folder has a `page` layout, Asguard's own minimal one is used. A template
//! that leads outside the Site Directory through a symlink isn't read: using
//! it is an error.
//!
//! Like Pelican, templates use `trim_blocks` and `lstrip_blocks`.
//! `.html.jinja`, `.html` and `.jinja` templates escape values for HTML, except the Page's HTML
//! and docinfo, which are trusted. Text escapes `&`, `<`, `>`, `"` and `'`,
//! as Jinja2's does; MiniJinja would also escape `/`, which changes every
//! URL in an attribute. A value that's none, such as a Page's missing
//! `description`, prints as nothing.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Component, Path, PathBuf},
};

use asguard_core::{
    config::SiteConfig,
    diagnostics::{Diagnostic, Place, Severity},
};

use crate::filters;
use minijinja::{
    AutoEscape, Environment, Error, ErrorKind, Output, State, UndefinedBehavior, Value,
    escape_formatter, syntax::SyntaxConfig,
};

/// The site's template folder, in the Site Directory. A Theme has one too.
pub const TEMPLATES_DIR: &str = "templates";

/// The layout of a Page without `:page-layout:`.
pub const DEFAULT_LAYOUT: &str = "page";

/// What a layout name can become, in order.
const EXTENSIONS: [&str; 3] = [".html.jinja", ".html", ".jinja"];

/// The template name of Asguard's own `page` layout. `/` can't start a
/// template file's name, so it can't hide one.
pub const BUILT_IN_PAGE: &str = "/asguard/page.html";

/// The built-in `page` layout.
const BUILT_IN_PAGE_SOURCE: &str = include_str!("layouts/page.html");

/// The template environment for one build. It's shared by every thread.
pub struct Layouts {
    env: Environment<'static>,
    folders: Vec<PathBuf>,
}

impl Layouts {
    /// The layouts of `site`, in `site_dir`.
    #[must_use]
    pub fn new(site: &SiteConfig, site_dir: &Path) -> Self {
        let mut folders = vec![site_dir.join(TEMPLATES_DIR)];
        if let Some(theme) = &site.theme {
            folders.push(site_dir.join(theme).join(TEMPLATES_DIR));
        }
        let mut env = Environment::new();
        if let Ok(syntax) = SyntaxConfig::builder()
            .trim_blocks(true)
            .lstrip_blocks(true)
            .build()
        {
            env.set_syntax(syntax);
        }
        env.set_formatter(format);
        env.set_auto_escape_callback(auto_escape);
        // `site.extra.twitter.card` is undefined, not an error, when the site
        // has no `twitter` table, so a theme's settings can be left out.
        env.set_undefined_behavior(UndefinedBehavior::Chainable);
        filters::add_to(
            &mut env,
            site.url.as_ref().map(AsRef::as_ref),
            site.time_zone(),
        );
        let search = folders.clone();
        let root = site_dir
            .canonicalize()
            .unwrap_or_else(|_| site_dir.to_owned());
        env.set_loader(move |name| load(&search, &root, name));
        Self { env, folders }
    }

    /// The template for layout `name`, or `None` when there's none. A name
    /// with a `/`, or one that starts with `.`, is never found.
    ///
    /// # Errors
    ///
    /// Returns the I/O error when a folder can't be searched.
    pub fn find(&self, name: &str) -> io::Result<Option<String>> {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            return Ok(None);
        }
        for folder in &self.folders {
            for extension in EXTENSIONS {
                let template = format!("{name}{extension}");
                if is_file(&folder.join(&template))? {
                    return Ok(Some(template));
                }
            }
        }
        Ok((name == DEFAULT_LAYOUT).then(|| BUILT_IN_PAGE.to_owned()))
    }

    /// A `duplicate-layout` warning for each layout that one template folder
    /// has more than one file for, such as `review.html` and
    /// `review.html.jinja`. A folder that can't be read is skipped: looking
    /// for a layout in it reports the problem.
    #[must_use]
    pub fn duplicates(&self) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for folder in &self.folders {
            let Ok(entries) = fs::read_dir(folder) else {
                continue;
            };
            let mut files: Vec<String> = entries
                .filter_map(Result::ok)
                .filter(|entry| is_file(&entry.path()).unwrap_or(false))
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect();
            files.sort();
            let mut layouts: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            for file in &files {
                if let Some((name, _)) = EXTENSIONS
                    .iter()
                    .find_map(|extension| Some((file.strip_suffix(extension)?, extension)))
                {
                    layouts.entry(name).or_default().push(file);
                }
            }
            for (name, mut found) in layouts {
                if found.len() < 2 {
                    continue;
                }
                // In lookup order: the first is used.
                found.sort_by_key(|file| {
                    EXTENSIONS
                        .iter()
                        .position(|extension| file.strip_suffix(extension) == Some(name))
                });
                let used = found[0];
                let message = match found.as_slice() {
                    [first, second] => format!("`{first}` and `{second}` are both layout `{name}`"),
                    [first, second, third, ..] => {
                        format!("`{first}`, `{second}` and `{third}` are all layout `{name}`")
                    }
                    _ => unreachable!("a duplicate has at least two files"),
                };
                let mut diagnostic = Diagnostic::new(
                    Severity::Warning,
                    "duplicate-layout",
                    format!("{message}, so `{used}` is used"),
                )
                .with_advice("Remove or rename the others.");
                diagnostic.place = Some(Place {
                    file: folder.join(used),
                    line: None,
                    column: None,
                });
                diagnostics.push(diagnostic);
            }
        }
        diagnostics
    }

    /// The file `template` comes from, for locating its errors. `None` for
    /// the built-in layout.
    #[must_use]
    pub fn path(&self, template: &str) -> Option<PathBuf> {
        let relative = relative(template)?;
        self.folders
            .iter()
            .map(|folder| folder.join(&relative))
            .find(|path| path.is_file())
    }

    /// Render `template` with `context`.
    ///
    /// # Errors
    ///
    /// Returns MiniJinja's error when the template, or one it uses, can't be
    /// loaded, doesn't compile, or fails.
    pub fn render(&self, template: &str, context: Value) -> Result<String, Error> {
        self.env.get_template(template)?.render(context)
    }
}

/// How a template's values are escaped, from its name. A layout's name is
/// `review.html.jinja`, `review.html` or `review.jinja`, and all three are
/// HTML. A name with its own
/// type before `.jinja`, such as `feed.xml.jinja` or `robots.txt.jinja`,
/// follows MiniJinja's rules: `.xml` and `.html` are escaped for HTML, and
/// the rest aren't.
fn auto_escape(name: &str) -> AutoEscape {
    let file = name.rsplit('/').next().unwrap_or(name);
    match file.strip_suffix(".jinja") {
        Some(stem) if !stem.contains('.') => AutoEscape::Html,
        _ => minijinja::default_auto_escape_callback(name),
    }
}

/// MiniJinja's formatter, but text is escaped without `/`, and none (a
/// missing description, say) prints as nothing, as an undefined value does.
fn format(out: &mut Output, state: &mut State, value: &Value) -> Result<(), Error> {
    if value.is_none() {
        return Ok(());
    }
    if matches!(state.auto_escape(), AutoEscape::Html)
        && !value.is_safe()
        && let Some(text) = value.as_str()
    {
        out.write_str(&filters::escape_html(text))?;
        return Ok(());
    }
    escape_formatter(out, state, value)
}

/// The MiniJinja loader: the built-in layout, or the first folder's file.
/// The file must stay inside `root`, the canonical Site Directory, once
/// symlinks are followed.
fn load(folders: &[PathBuf], root: &Path, name: &str) -> Result<Option<String>, Error> {
    if name == BUILT_IN_PAGE {
        return Ok(Some(BUILT_IN_PAGE_SOURCE.to_owned()));
    }
    let Some(relative) = relative(name) else {
        return Ok(None);
    };
    let unreadable = |err: io::Error| {
        Error::new(
            ErrorKind::InvalidOperation,
            format!("can't read template `{name}`"),
        )
        .with_source(err)
    };
    for folder in folders {
        let real = match folder.join(&relative).canonicalize() {
            Ok(real) => real,
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                continue;
            }
            Err(err) => return Err(unreadable(err)),
        };
        if !real.starts_with(root) {
            return Err(Error::new(
                ErrorKind::InvalidOperation,
                format!(
                    "template `{name}` leads outside the site directory through a symlink, so it isn't read"
                ),
            ));
        }
        return fs::read_to_string(real).map(Some).map_err(unreadable);
    }
    Ok(None)
}

/// A template name as a relative path: `/`-separated, with no `..`, empty
/// or absolute parts.
fn relative(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    let normal = !name.is_empty()
        && !name.contains('\\')
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    normal.then(|| path.to_path_buf())
}

fn is_file(path: &Path) -> io::Result<bool> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(err)
            if matches!(
                err.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(false)
        }
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::{AutoEscape, auto_escape};

    #[test]
    fn layouts_are_html_whatever_their_extension() {
        for name in [
            "review.html",
            "review.jinja",
            "partials/footer.jinja",
            "page.html.jinja",
            "feed.xml.jinja",
        ] {
            assert!(matches!(auto_escape(name), AutoEscape::Html), "{name}");
        }
        for name in ["robots.txt.jinja", "notes.txt", "README"] {
            assert!(matches!(auto_escape(name), AutoEscape::None), "{name}");
        }
    }
}
