//! Asguard's own template filters (issue #10). They're generic: anything a
//! single theme needs, such as star ratings, belongs in that theme's macros.
//!
//! - `date(format)` formats a date with strftime specifiers, such as
//!   `{{ page.pubdate|date("%a %-d %B, %Y") }}`. It takes the dates
//!   Asguard gives templates, which are RFC 3339 text such as
//!   `2023-05-28T00:00:00-07:00`, and any date a header can hold, such as a
//!   `page-gigdate` of `2022-05-09 20:00:00-08:00`. A date is shown in the
//!   site time zone, and one without an offset is read in it. A missing date
//!   gives nothing.
//! - `ordinal` gives the English suffix for a number: `28` gives `th`, so
//!   `{{ day }}{{ day|ordinal }}` prints `28th`. Text that's a number works.
//! - `absolute_url` puts the site's `url` in front of a root-relative URL,
//!   for Open Graph and other metadata. Without a site `url`, or for a URL
//!   that already has a scheme, the URL stays as it is.
//! - `escape` (and `e`) escapes `&`, `<`, `>`, `"` and `'`, as Asguard
//!   escapes every value. MiniJinja's own would also escape `/`.

use asguard_core::meta::parse_date;
use jiff::{fmt::strtime, tz::TimeZone};
use minijinja::{Environment, Error, ErrorKind, Value};

/// Add the filters to `env`. `site_url` is the site's `url`, ending in `/`,
/// and `tz` its time zone, for dates without an offset.
pub fn add_to(env: &mut Environment<'_>, site_url: Option<&str>, tz: TimeZone) {
    env.add_filter("date", move |value: &Value, format: &str| {
        date(&tz, value, format)
    });
    env.add_filter("ordinal", ordinal);
    env.add_filter("escape", escape);
    env.add_filter("e", escape);
    let base = site_url.map(|url| url.trim_end_matches('/').to_owned());
    env.add_filter("absolute_url", move |url: &str| {
        absolute_url(base.as_deref(), url)
    });
}

/// `& < > " '` as entities, as Jinja2 escapes them.
pub(crate) fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(character),
        }
    }
    out
}

fn escape(value: &Value) -> Value {
    if value.is_safe() {
        return value.clone();
    }
    if value.is_undefined() || value.is_none() {
        return Value::from_safe_string(String::new());
    }
    Value::from_safe_string(escape_html(&value.to_string()))
}

fn date(tz: &TimeZone, value: &Value, format: &str) -> Result<Value, Error> {
    if value.is_undefined() || value.is_none() {
        return Ok(Value::UNDEFINED);
    }
    let invalid = |detail: String| Error::new(ErrorKind::InvalidOperation, detail);
    let Some(text) = value.as_str() else {
        return Err(invalid(format!("`date` needs a date, not `{value}`")));
    };
    let zoned = parse_date(text, tz)
        .map_err(|err| invalid(format!("`date` needs a date, not `{text}`: {err}")))?;
    strtime::format(format, &zoned)
        .map(Value::from)
        .map_err(|err| invalid(format!("`date` can't use the format `{format}`: {err}")))
}

fn ordinal(value: &Value) -> Result<&'static str, Error> {
    let number = match value.as_i64() {
        Some(number) => number,
        None => value
            .as_str()
            .and_then(|text| text.trim().parse::<i64>().ok())
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidOperation,
                    format!("`ordinal` needs a number, not `{value}`"),
                )
            })?,
    };
    let number = number.unsigned_abs();
    Ok(if (11..=13).contains(&(number % 100)) {
        "th"
    } else {
        match number % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    })
}

fn absolute_url(base: Option<&str>, url: &str) -> String {
    match base {
        Some(base) if url.starts_with('/') && !url.starts_with("//") => format!("{base}{url}"),
        _ => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use minijinja::{Environment, context};

    fn render(template: &str, site_url: Option<&str>) -> String {
        let mut env = Environment::new();
        super::add_to(
            &mut env,
            site_url,
            jiff::tz::TimeZone::get("America/Vancouver").unwrap(),
        );
        env.render_str(template, context! { when => "2022-09-21T19:30:00-07:00" })
            .unwrap_or_else(|err| format!("error: {err}"))
    }

    #[test]
    fn date_formats_header_dates_in_the_site_time_zone() {
        assert_eq!(
            render(r#"{{ when|date("%a %-d %B, %Y %H:%M %:z") }}"#, None),
            "Wed 21 September, 2022 19:30 -07:00"
        );
        assert_eq!(
            render(r#"{{ "2023-05-28"|date("%Y/%m") }}"#, None),
            "2023/05"
        );
        assert_eq!(
            render(
                r#"{{ "2022-05-09 20:00:00-05:00"|date("%-d %H:%M") }}"#,
                None
            ),
            "9 18:00"
        );
        assert_eq!(render(r#"[{{ missing|date("%Y") }}]"#, None), "[]");
        assert!(
            render(r#"{{ "soon"|date("%Y") }}"#, None).contains("`date` needs a date, not `soon`")
        );
    }

    #[test]
    fn ordinal_suffixes() {
        let suffixes = render(
            "{% for n in [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 101, 111] %}{{ n|ordinal }} {% endfor %}",
            None,
        );
        assert_eq!(suffixes, "st nd rd th th th th st nd rd st th ");
        assert_eq!(render(r#"{{ "28"|ordinal }}"#, None), "th");
    }

    #[test]
    fn absolute_urls_need_a_site_url() {
        let site = Some("https://example.test/");
        assert_eq!(
            render(r#"{{ "/blog/x/"|absolute_url }}"#, site),
            "https://example.test/blog/x/"
        );
        assert_eq!(
            render(r#"{{ "https://other.test/"|absolute_url }}"#, site),
            "https://other.test/"
        );
        assert_eq!(render(r#"{{ "/blog/x/"|absolute_url }}"#, None), "/blog/x/");
    }

    #[test]
    fn escape_leaves_slashes() {
        assert_eq!(
            render(r#"{{ "a/b & <c> 'd'"|escape }}"#, None),
            "a/b &amp; &lt;c&gt; &#39;d&#39;"
        );
    }
}
