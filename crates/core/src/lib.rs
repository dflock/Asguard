//! Asguard's core: site configuration, the Site Model, the site include
//! provider and the build pipeline. See `asguard-plan-v5.md` §3.

pub use acdc_parser;

pub mod cascade;
pub mod collections;
pub mod config;
pub mod diagnostics;
pub mod discovery;
pub mod docinfo;
pub mod includes;
pub mod index_json;
pub mod meta;
pub mod parse;
pub mod site;
pub mod taxonomy;
pub mod urls;
pub mod validate;
pub mod words;
pub mod xrefs;
