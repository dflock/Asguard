# `site.toml`

A site has one `site.toml`, in the site directory (`--site <DIR>`, default the current directory). An unknown key is an error, reported with its line and column. Later issues add their own settings (Collections, Listings, Menus, Redirect Rules).

## Settings

| Key | Type | Default | Meaning |
|---|---|---|---|
| `title` | string | required | The site title. Documents get it as `site-title`. |
| `url` | string | none | The absolute site URL, `http://` or `https://`, with no query or fragment. A trailing `/` is added. Documents get it as `site-url`. Without it, links are root-relative and no Feeds or sitemap are written. |
| `publish_drafts` | boolean | `false` | Publish Drafts. The `draft` Profile sets it. |
| `feeds.enabled` | boolean | on when `url` is set | Write Feeds. `true` without `url` is an error. |
| `sitemap.enabled` | boolean | on when `url` is set | Write the sitemap. `true` without `url` is an error. |
| `attributes` | table | empty | AsciiDoc attributes for every Page. A document can override them. |
| `profiles.<name>` | table | none | A Profile (below). |

Attribute values are strings. `true` sets an attribute with an empty value, `false` unsets it, and numbers are written as text.

## Profiles

A Profile is a `[profiles.<name>]` table that holds any of the settings above except `profiles`. Its `attributes` are locked: a document can't override them. A name uses lowercase letters, digits, `-` and `_`, and starts with a letter or digit.

`--profile a,b` (or `-p a -p b`) applies the Profiles in the order given, on top of the base settings:

- A setting set by a later Profile replaces the same setting from an earlier one. `--profile a,b` and `--profile b,a` can give different results.
- An attribute set by a later Profile replaces the same attribute from an earlier one. Attributes that only one Profile sets are kept.
- A name given twice is applied twice, in its places in the list.
- An unknown name is an error that lists the defined Profiles.

The `draft` Profile always exists. It sets `publish_drafts = true` and the locked attribute `draft`, so `ifdef::draft[]` content appears only in draft builds. A `[profiles.draft]` table adds to it, applied after the built-in settings.

The Profiles applied are part of every Page's build key, so a cached Page is never reused across different Profiles.

`asguard config` prints the settings with the Profiles applied.

## Example

The author's site: a local preview by default, and `--profile publish` for the published build.

```toml
title = "duncan\u00ADlock\u00AD.net"
url = "http://duncanlock.test"

[feeds]
enabled = false

[sitemap]
enabled = false

[profiles.publish]
url = "https://duncanlock.net"
feeds.enabled = true
sitemap.enabled = true
```

`asguard config --profile publish,draft` shows a build of the published site with Drafts.
