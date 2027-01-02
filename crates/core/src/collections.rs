//! Collections (plan v5 §4 "Collections and permalinks", issue #19).
//!
//! A Collection is every Page under one folder of the Content Folder, such
//! as the blog's `posts/`. Its Pages take their URLs from its `permalink`
//! rather than `page_url`, and the Site Model keeps them in its `sort`
//! order, newest first.
//!
//! A Collection's Page is dated by `:page-pubdate:`, or else by a date at the
//! start of its file name, as in `2024-05-08-my-post.adoc`. That prefix isn't
//! part of the default slug. A Draft with neither is dated by
//! `:page-draftdate:`. `{year}`, `{month}` and `{day}` are the date as it's
//! written, in the offset it's written with.

use std::path::Path;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// One `[collections.<name>]` table, checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Collection {
    /// Its folder in the Content Folder, with `/` between names and none at
    /// the end, such as `posts`.
    pub folder: String,
    /// The URL pattern for its Pages.
    pub permalink: String,
    /// The date its Pages are sorted by, newest first.
    pub sort: SortKey,
}

impl Collection {
    /// Whether the Page at `source`, a path in the Content Folder, is in it.
    #[must_use]
    pub fn holds(&self, source: &Path) -> bool {
        source
            .parent()
            .is_some_and(|parent| parent.starts_with(&self.folder))
    }

    /// The first folder below the Collection's folder on the way to
    /// `source`, which gives a Page its default Category: `tech` for
    /// `posts/tech/til/foo.adoc` in `posts`. None for a Page directly in
    /// the Collection's folder, or outside it.
    #[must_use]
    pub fn subfolder(&self, source: &Path) -> Option<String> {
        let below = source.parent()?.strip_prefix(&self.folder).ok()?;
        below
            .components()
            .next()
            .map(|name| name.as_os_str().to_string_lossy().into_owned())
    }
}

/// The Collection a Page is in, as [`crate::meta::page_meta`] needs it.
#[derive(Clone, Debug)]
pub struct Membership<'a> {
    /// The Collection's name.
    pub name: &'a str,
    /// The first folder below the Collection's, if any.
    pub subfolder: Option<String>,
}

/// The date a Collection is sorted by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SortKey {
    /// `:page-pubdate:`.
    #[default]
    Pubdate,
    /// `:page-draftdate:`.
    Draftdate,
    /// `revdate`.
    Revdate,
}

/// A `2024-05-08-` at the start of a file name: the date, and the rest of
/// the name. The rest can't be empty.
#[must_use]
pub fn date_prefix(stem: &str) -> Option<(Date, &str)> {
    let bytes = stem.as_bytes();
    let shape = bytes.len() > 11
        && bytes[..10]
            .iter()
            .enumerate()
            .all(|(index, byte)| match index {
                4 | 7 => *byte == b'-',
                _ => byte.is_ascii_digit(),
            })
        && bytes[10] == b'-';
    if !shape {
        return None;
    }
    let date = Date::new(
        stem[0..4].parse().ok()?,
        stem[5..7].parse().ok()?,
        stem[8..10].parse().ok()?,
    )
    .ok()?;
    Some((date, &stem[11..]))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use jiff::civil::date;

    use super::{Collection, SortKey, date_prefix};

    #[test]
    fn a_date_prefix_is_a_whole_date_then_a_name() {
        assert_eq!(
            date_prefix("2024-05-08-my-post"),
            Some((date(2024, 5, 8), "my-post"))
        );
        for stem in [
            "2024-05-08",
            "2024-05-08-",
            "2024-5-08-post",
            "2024-13-08-post",
            "2024-02-30-post",
            "2024_05_08-post",
            "my-post",
        ] {
            assert_eq!(date_prefix(stem), None, "{stem}");
        }
    }

    #[test]
    fn a_collection_holds_pages_at_any_depth_below_its_folder() {
        let blog = Collection {
            folder: "posts".to_owned(),
            permalink: "/blog/{slug}/".to_owned(),
            sort: SortKey::Pubdate,
        };
        assert!(blog.holds(Path::new("posts/a.adoc")));
        assert!(blog.holds(Path::new("posts/tech/a.adoc")));
        assert!(!blog.holds(Path::new("postscript/a.adoc")));
        assert!(!blog.holds(Path::new("posts.adoc")));
        assert!(!blog.holds(Path::new("pages/a.adoc")));
    }

    #[test]
    fn the_subfolder_is_the_first_folder_below_the_collections() {
        let blog = Collection {
            folder: "posts".to_owned(),
            permalink: "/blog/{slug}/".to_owned(),
            sort: SortKey::Pubdate,
        };
        let subfolder = |source: &str| blog.subfolder(Path::new(source));
        assert_eq!(subfolder("posts/tech/til/a.adoc").as_deref(), Some("tech"));
        assert_eq!(
            subfolder("posts/home & garden/a.adoc").as_deref(),
            Some("home & garden")
        );
        assert_eq!(subfolder("posts/a.adoc"), None);
        assert_eq!(subfolder("pages/a.adoc"), None);
    }
}
