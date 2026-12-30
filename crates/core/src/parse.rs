//! Parser configuration (plan v5 §3, issue #3).
//!
//! acdc's library defaults (`Secure`) are wrong for a site generator, so every
//! setting is explicit here. The converter adds its own attributes on top, in
//! `asguard-render`.

use acdc_parser::{AttributeValue, CompatibilityMode, OptionsBuilder, SafeMode};

use crate::config::{Attribute, SiteConfig};

/// The `docinfodir` every document gets, relative to the site directory.
/// Documents can't change it. Asguard reads docinfo files itself (#9),
/// because embedded output omits them.
pub const DOCINFO_DIR: &str = "docinfo";

/// Parser options for every Page of `site`, before the converter adds its
/// attributes and before each Page gets its include loader.
///
/// - Safe mode `Unsafe`: includes resolve relative to the including file, as
///   in Asciidoctor. The site include provider (#4) enforces the sandbox.
/// - `CompatibilityMode::Asciidoctor`, set explicitly.
/// - Unknown block macros give located warnings.
/// - `docdir`, `docfile` and `user-home` don't reveal the build machine's paths.
/// - The include budget comes from `includes.max_total_bytes`.
/// - Locked attributes: Asguard's own (`env`, `site-gen`, `site-title`, ...)
///   and the Profiles'. Defaults: `attribute-missing=warn`, `docinfo=shared`,
///   then the site's.
///
/// No extension registry is set, so parses use acdc's compact storage.
#[must_use]
pub fn parser_options(site: &SiteConfig) -> OptionsBuilder {
    let include_budget = usize::try_from(site.max_total_include_bytes).unwrap_or(usize::MAX);
    acdc_parser::Options::builder()
        .with_safe_mode(SafeMode::Unsafe)
        .with_compatibility_mode(CompatibilityMode::Asciidoctor)
        .with_unknown_block_macro_warnings(true)
        .with_conceal_paths(true)
        .with_max_total_include_bytes(include_budget)
        .with_attributes(locked_attributes(site))
        .with_defaults(default_attributes(site))
}

/// Attributes documents can't override. Asguard's own come last, so they win
/// (`site.toml` can't set them anyway).
fn locked_attributes(site: &SiteConfig) -> Vec<(String, AttributeValue<'static>)> {
    let mut attributes: Vec<(String, AttributeValue<'static>)> = site
        .locked_attributes
        .iter()
        .map(|(name, value)| (name.clone(), value_of(value)))
        .collect();
    let site_url = site
        .url
        .as_ref()
        .map_or(AttributeValue::Bool(false), |url| {
            url.as_str().to_owned().into()
        });
    attributes.extend([
        ("env".to_owned(), "site".into()),
        ("env-site".to_owned(), AttributeValue::Bool(true)),
        ("site-gen".to_owned(), "asguard".into()),
        ("site-gen-asguard".to_owned(), AttributeValue::Bool(true)),
        ("site-title".to_owned(), site.title.clone().into()),
        ("site-url".to_owned(), site_url),
        ("experimental".to_owned(), AttributeValue::Bool(true)),
        // Image reads for data-uri bypass the include provider (acdc #628).
        ("data-uri".to_owned(), AttributeValue::Bool(false)),
        ("docinfodir".to_owned(), DOCINFO_DIR.into()),
    ]);
    attributes
}

/// Attributes documents can override.
fn default_attributes(site: &SiteConfig) -> Vec<(String, AttributeValue<'static>)> {
    let mut attributes = vec![
        ("attribute-missing".to_owned(), "warn".into()),
        // Asguard reads the files itself (`docinfo` in asguard-core).
        ("docinfo".to_owned(), "shared".into()),
    ];
    attributes.extend(
        site.attributes
            .iter()
            .map(|(name, value)| (name.clone(), value_of(value))),
    );
    attributes
}

pub(crate) fn value_of(attribute: &Attribute) -> AttributeValue<'static> {
    match attribute {
        Attribute::Set(value) => value.clone().into(),
        Attribute::Unset => AttributeValue::Bool(false),
    }
}
