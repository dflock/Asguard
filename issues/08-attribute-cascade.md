# #8: Attribute cascade

**Milestone:** M1 · **Depends on:** [#3](03-parser-converter-config.md), [#5](05-discovery.md) · **Plan:** §4 Layered attributes

## Why

Site config, then per-directory `_attributes.adoc`, then the header, then CLI `-a`: site-wide variables with no shortcode syntax.

## Scope

- Site config and `_attributes.adoc` into `with_defaults`; CLI `-a` and Profile attributes into `with_attributes`.
- Parse each `_attributes.adoc` once per folder and lift its header attributes.
- Built-in page attributes (`page-relative-src-path`, `page-url` once URLs exist).

## Done when

- A test site shows each layer overriding the one before, and a locked attribute beating the header.
