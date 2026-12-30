//! Layouts: MiniJinja templates that wrap a Page's HTML (plan v5 §5,
//! issue #9).
//!
//! A Page names its layout with `:page-layout:`, and gets `page` without one.
//! Layout `review` is the template `review.html` or, failing that,
//! `review.html.j2`, so Pelican themes keep their file names. Templates are
//! looked up in the site's `templates/`, then the Theme's `templates/`, and
//! the first folder with either file wins. Templates that `extends`,
//! `include` or `import` other templates find them the same way. When neither
//! folder has a `page` layout, Asguard's own minimal one is used.
//!
//! Like Pelican, templates use `trim_blocks` and `lstrip_blocks`. `.html`
//! and `.html.j2` templates escape values for HTML, except the Page's HTML
//! and docinfo, which are trusted. Text escapes `&`, `<`, `>`, `"` and `'`,
//! as Jinja2's does; MiniJinja would also escape `/`, which changes every
//! URL in an attribute. A value that's none, such as a Page's missing
//! `description`, prints as nothing.

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

use asguard_core::config::SiteConfig;
use minijinja::{
    AutoEscape, Environment, Error, ErrorKind, Output, State, Value, escape_formatter,
    syntax::SyntaxConfig,
};

/// The site's template folder, in the Site Directory. A Theme has one too.
pub const TEMPLATES_DIR: &str = "templates";

/// The layout of a Page without `:page-layout:`.
pub const DEFAULT_LAYOUT: &str = "page";

/// What a layout name can become, in order.
const EXTENSIONS: [&str; 2] = [".html", ".html.j2"];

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
        let search = folders.clone();
        env.set_loader(move |name| load(&search, name));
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
        let mut start = 0;
        for (index, byte) in text.bytes().enumerate() {
            let entity = match byte {
                b'&' => "&amp;",
                b'<' => "&lt;",
                b'>' => "&gt;",
                b'"' => "&quot;",
                b'\'' => "&#39;",
                _ => continue,
            };
            out.write_str(&text[start..index])?;
            out.write_str(entity)?;
            start = index + 1;
        }
        out.write_str(&text[start..])?;
        return Ok(());
    }
    escape_formatter(out, state, value)
}

/// The MiniJinja loader: the built-in layout, or the first folder's file.
fn load(folders: &[PathBuf], name: &str) -> Result<Option<String>, Error> {
    if name == BUILT_IN_PAGE {
        return Ok(Some(BUILT_IN_PAGE_SOURCE.to_owned()));
    }
    let Some(relative) = relative(name) else {
        return Ok(None);
    };
    for folder in folders {
        match fs::read_to_string(folder.join(&relative)) {
            Ok(source) => return Ok(Some(source)),
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) => {}
            Err(err) => {
                return Err(Error::new(
                    ErrorKind::InvalidOperation,
                    format!("can't read template `{name}`"),
                )
                .with_source(err));
            }
        }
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
