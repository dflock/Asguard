//! Spike S1: can the `blueprint` theme's Jinja2 templates run in MiniJinja?
//!
//!   cargo run --release -- <templates-dir> [--strip-assets]
//!
//! 1. Compiles every `*.j2` template and reports syntax errors.
//! 2. Renders each page-level template with a stub context shaped like
//!    Pelican's, with the theme's custom filters ported to Rust.
//!
//! `--strip-assets` rewrites webassets' `{% assets %}…{% endassets %}` to its
//! body, so the rest of `base.html.j2` can be checked past that tag.
//!
//! Throwaway code: findings go in `spike/RESULTS.md`.

use std::{collections::BTreeMap, env, fmt, fs, path::PathBuf, sync::Arc};

use minijinja::{
    Environment, Error, ErrorKind, State, Value, context,
    value::{Enumerator, Object, ObjectRepr},
};

// ---------------------------------------------------------------- dates

/// A date as Asguard would hand it to a theme: attributes for `groupby`
/// (`date.year`), an `isoformat()` method for Pelican-era templates, and an
/// ISO rendering by default.
#[derive(Debug, Clone, Copy)]
struct Date {
    year: i64,
    month: i64,
    day: i64,
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}T00:00:00-08:00", self.year, self.month, self.day)
    }
}

impl Object for Date {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        match key.as_str()? {
            "year" => Some(Value::from(self.year)),
            "month" => Some(Value::from(self.month)),
            "day" => Some(Value::from(self.day)),
            _ => None,
        }
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        _args: &[Value],
    ) -> Result<Value, Error> {
        match method {
            "isoformat" => Ok(Value::from(self.to_string())),
            _ => Err(Error::new(ErrorKind::UnknownMethod, format!("Date has no method {method}"))),
        }
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

fn date(year: i64, month: i64, day: i64) -> Value {
    Value::from_object(Date { year, month, day })
}

fn as_date(value: &Value) -> Result<Date, Error> {
    value
        .downcast_object_ref::<Date>()
        .copied()
        .ok_or_else(|| Error::new(ErrorKind::InvalidOperation, "expected a date"))
}

// ---------------------------------------------------------------- tags

/// Pelican's `Tag` and `Category`: prints as its name, with `url` and `slug`.
#[derive(Debug)]
struct Named {
    name: String,
    url: String,
}

impl Object for Named {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        match key.as_str()? {
            "name" => Some(Value::from(self.name.clone())),
            "url" => Some(Value::from(self.url.clone())),
            "slug" => Some(Value::from(self.url.trim_end_matches(".html").rsplit('/').next()?)),
            _ => None,
        }
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Str(&["name", "url", "slug"])
    }

    /// Without this, `|sort` leaves Tags in their original order.
    fn custom_cmp(self: &Arc<Self>, other: &minijinja::value::DynObject) -> Option<std::cmp::Ordering> {
        let other = other.downcast_ref::<Self>()?;
        Some(self.name.to_lowercase().cmp(&other.name.to_lowercase()))
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

fn tag(name: &str) -> Value {
    Value::from_object(Named {
        name: name.to_owned(),
        url: format!("tag/{}.html", name.to_lowercase().replace(' ', "-")),
    })
}

/// Pelican's paginator page: `has_previous()` and friends are methods.
#[derive(Debug)]
struct PaginatorPage {
    number: i64,
    pages: i64,
    objects: Vec<Value>,
}

impl Object for PaginatorPage {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        match key.as_str()? {
            "number" => Some(Value::from(self.number)),
            "object_list" => Some(Value::from(self.objects.clone())),
            _ => None,
        }
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        _args: &[Value],
    ) -> Result<Value, Error> {
        Ok(match method {
            "has_previous" => Value::from(self.number > 1),
            "has_next" => Value::from(self.number < self.pages),
            "has_other_pages" => Value::from(self.pages > 1),
            "previous_page_number" => Value::from(self.number - 1),
            "next_page_number" => Value::from(self.number + 1),
            _ => return Err(Error::new(ErrorKind::UnknownMethod, format!("no method {method}"))),
        })
    }
}

// ---------------------------------------------------------------- filters
// Ported from `plugins/extra_jinja_filters/extra_jinja_filters.py`.

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn suffix(day: i64) -> &'static str {
    if (11..=13).contains(&day) {
        return "th";
    }
    match day % 10 {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    }
}

/// `{S}` in Pelican's `custom_strftime`: the day plus a wrapped suffix.
fn day_with_suffix(d: Date) -> String {
    format!("{}<span class=\"day_suffix\">{}</span>", d.day, suffix(d.day))
}

/// Sakamoto's algorithm; 0 = Monday.
fn weekday(d: Date) -> usize {
    const T: [i64; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if d.month < 3 { d.year - 1 } else { d.year };
    let sunday_based = (y + y / 4 - y / 100 + y / 400 + T[(d.month - 1) as usize] + d.day) % 7;
    ((sunday_based + 6) % 7) as usize
}

fn archive_date_format(value: Value) -> Result<Value, Error> {
    let d = as_date(&value)?;
    Ok(Value::from_safe_string(format!(
        "{} {}, {}",
        day_with_suffix(d),
        MONTHS[(d.month - 1) as usize],
        d.year
    )))
}

fn sidebar_date_format(value: Value) -> Result<Value, Error> {
    let d = as_date(&value)?;
    Ok(Value::from_safe_string(format!(
        "{} {} {}, {}",
        WEEKDAYS[weekday(d)],
        day_with_suffix(d),
        MONTHS[(d.month - 1) as usize],
        d.year
    )))
}

fn month_name(month: i64) -> Result<String, Error> {
    MONTHS
        .get((month - 1) as usize)
        .map(|m| (*m).to_owned())
        .ok_or_else(|| Error::new(ErrorKind::InvalidOperation, "month out of range"))
}

fn rating(rate: i64, outof: i64) -> Value {
    let mut out = String::from("<span class=\"rating\">");
    for i in 1..=outof {
        let star = if i <= rate { "star-full" } else { "star-empty" };
        out.push_str(&format!("<i class=\"icon\"><svg><use href=\"#{star}\"></use></svg></i>"));
    }
    out.push_str(&format!("</span>&#8239;{rate}/{outof}"));
    Value::from_safe_string(out)
}

fn pairs(value: &Value) -> Result<Vec<Value>, Error> {
    Ok(value.try_iter()?.collect())
}

fn tagsort_count(tags: Value, reverse: Option<bool>) -> Result<Value, Error> {
    let mut v = pairs(&tags)?;
    v.sort_by_key(|p| p.get_item_by_index(1).ok().and_then(|a| a.len()).unwrap_or(0));
    if reverse.unwrap_or(true) {
        v.reverse();
    }
    Ok(Value::from(v))
}

fn tagsort_name(tags: Value, reverse: Option<bool>) -> Result<Value, Error> {
    let mut v = pairs(&tags)?;
    v.sort_by_key(|p| p.get_item_by_index(0).map(|t| t.to_string()).unwrap_or_default());
    if reverse.unwrap_or(false) {
        v.reverse();
    }
    Ok(Value::from(v))
}

/// Typogrify's `amp`: wrap ampersands in `<span class="amp">`. Input is
/// escaped first, because the filter's output is marked safe.
fn typogrify_amp(value: Value) -> Value {
    let escaped = minijinja::HtmlEscape(&value.to_string()).to_string();
    Value::from_safe_string(escaped.replace("&amp;", "<span class=\"amp\">&amp;</span>"))
}

fn index_template(article: Value, templates_for_tags: Value) -> Result<String, Error> {
    if let Ok(tags) = article.get_attr("tags").and_then(|t| Ok(pairs(&t)?)) {
        for t in tags {
            let name = t.to_string();
            if let Ok(chosen) = templates_for_tags.get_item(&Value::from(name))
                && !chosen.is_undefined()
            {
                return Ok(format!("index_item_{chosen}.html.j2"));
            }
        }
    }
    Ok("index_item_default.html.j2".to_owned())
}

// ---------------------------------------------------------------- context

fn article(slug: &str, title: &str, d: Value, tags: &[&str]) -> Value {
    context! {
        title => title,
        slug => slug,
        url => format!("blog/2023/05/28/{slug}/"),
        date => d.clone(),
        modified => date(2024, 1, 2),
        last_modified_date => date(2024, 1, 2),
        created => Value::UNDEFINED,
        tags => tags.iter().map(|t| tag(t)).collect::<Vec<_>>(),
        category => tag("tech"),
        author => "Duncan Lock",
        summary => Value::from_safe_string("<p>A summary with <em>markup</em> &amp; an ampersand.</p>".into()),
        content => Value::from_safe_string("<div class=\"paragraph\"><p>Body &amp; <code>&lt;code&gt;</code>.</p></div>".into()),
        toc => Value::from_safe_string("<ul><li><a href=\"#one\">One</a></li></ul>".into()),
        stats => context! { read_mins => 4, wc => 812 },
        series => context! {
            name => "Speedrunning",
            index => 2,
            all => vec![context! { title => "Part 1", url => "blog/p1/" }, context! { title => "Part 2", url => "blog/p2/" }],
        },
        related_posts => vec![context! { title => "Related", url => "blog/r/", meta_description => "About R & D" }],
        rating => 4,
        venue => "Orpheum Theatre",
        artist => "Sigur Rós",
        schema => Value::UNDEFINED,
        thumbnail => Value::UNDEFINED,
    }
}

fn site_context(articles: &[Value]) -> BTreeMap<&'static str, Value> {
    let tags = vec![
        Value::from(vec![tag("linux"), Value::from(articles.to_vec())]),
        Value::from(vec![tag("Sigur Rós"), Value::from(articles[..1].to_vec())]),
    ];
    let link = |text: &str, url: &str| Value::from(vec![Value::from(text), Value::from_safe_string("<svg></svg>".into()), Value::from(url)]);
    BTreeMap::from([
        ("SITENAME", Value::from_safe_string("duncan&shy;lock&shy;.net".into())),
        ("SITEURL", Value::from("https://example.test")),
        ("SITE_TITLE", Value::from("Example site")),
        ("SITE_DESCRIPTION", Value::from("Blog, recipes & résumé")),
        ("SITE_DOMAIN", Value::from("example.test")),
        ("AUTHOR", Value::from("Duncan Lock")),
        ("DEFAULT_PAGESCHEMA", Value::from("article")),
        ("COPYRIGHT_FROM", Value::from(1998)),
        ("COPYRIGHT_UNTIL", Value::from(2026)),
        ("COLOPHON", Value::from(true)),
        ("COLOPHON_TITLE", Value::from("About")),
        ("COLOPHON_CONTENT", Value::from_safe_string("<a href=\"/\">Made &amp; written by a human</a>".into())),
        ("DISPLAY_CATEGORIES_ON_MENU", Value::from(true)),
        ("SHOW_THEME_SWITCHER", Value::from(true)),
        ("OPEN_GRAPH_METADATA", Value::from(true)),
        ("DUBLIN_CORE_METADATA", Value::from(true)),
        ("TWITTER_CARD", Value::from(true)),
        ("TWITTER_USERNAME", Value::from("example")),
        ("FEED_ATOM", Value::from("feeds/all.atom.xml")),
        ("FEED_RSS", Value::from("feeds/all.rss.xml")),
        ("INDEX_TEMPLATE_FOR_TAG", context! { til => "minimal" }),
        ("ICONS", context! { home => Value::from_safe_string("<svg><use href=\"#home\" /></svg>".into()) }),
        ("ICON_SPRITE_SHEET_HASH", Value::from("abcd1234")),
        ("SITE_LINKS", Value::from(vec![link("Home", "/"), link("Tags", "/tags.html")])),
        ("LINKS", Value::from(vec![link("CV & Résumé", "/pages/cv.html")])),
        ("SOCIAL", Value::from(vec![link("Mastodon", "https://example.social/@x")])),
        ("HEADER_LINKS", Value::from(vec![link("til", "/tag/til.html")])),
        ("categories", Value::from(vec![Value::from(vec![tag("home & garden"), Value::from(articles.to_vec())])])),
        ("tags", Value::from(tags)),
        ("articles", Value::from(articles.to_vec())),
        ("dates", Value::from(articles.to_vec())),
        ("drafts", Value::from(articles[..1].to_vec())),
        ("draft_pages", Value::from(Vec::<Value>::new())),
        ("pages", Value::from(Vec::<Value>::new())),
        ("articles_page", Value::from_object(PaginatorPage { number: 2, pages: 3, objects: articles.to_vec() })),
        ("articles_paginator", context! { num_pages => 3 }),
        ("page_name", Value::from("index")),
    ])
}

// ---------------------------------------------------------------- main

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let dir = PathBuf::from(args.first().ok_or("usage: s1-minijinja <templates-dir> [--strip-assets]")?);
    let port = args.iter().any(|a| a == "--port");
    let strip_assets = port || args.iter().any(|a| a == "--strip-assets");

    let mut names: Vec<String> = fs::read_dir(&dir)?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".j2"))
        .collect();
    names.sort();

    let mut env = Environment::new();
    env.set_debug(true);
    // Pelican's documented Jinja defaults.
    env.set_syntax(
        minijinja::syntax::SyntaxConfig::builder()
            .trim_blocks(true)
            .lstrip_blocks(true)
            .build()?,
    );
    minijinja_contrib::add_to_environment(&mut env);
    env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
    let loader_dir = dir.clone();
    env.set_loader(move |name| {
        let Ok(mut src) = fs::read_to_string(loader_dir.join(name)) else {
            return Ok(None);
        };
        if strip_assets {
            src = strip_assets_tag(&src);
        }
        if port {
            for (file, from, to, _why) in PORT_REWRITES {
                if *file == name {
                    src = src.replace(from, to);
                }
            }
        }
        Ok(Some(src))
    });
    env.add_filter("archive_date_format", archive_date_format);
    env.add_filter("sidebar_date_format", sidebar_date_format);
    env.add_filter("month_name", month_name);
    env.add_filter("rating", rating);
    env.add_filter("tagsort_count", tagsort_count);
    env.add_filter("tagsort_name", tagsort_name);
    env.add_filter("typogrify_amp", typogrify_amp);
    env.add_filter("index_template", index_template);

    if port {
        println!("== Port rewrites");
        for (file, from, to, why) in PORT_REWRITES {
            println!("{file}: `{from}` -> `{to}` ({why})");
        }
        println!();
    }
    println!("== Compile ({} templates{})", names.len(), if strip_assets { ", assets tag stripped" } else { "" });
    let mut compile_errors = 0;
    for name in &names {
        if let Err(e) = env.get_template(name) {
            compile_errors += 1;
            println!("ERROR {name}: {}", describe(&e));
        }
    }
    println!("{} compiled, {compile_errors} errors", names.len() - compile_errors);

    let articles = vec![
        article("thanks-david-peter", "Thanks David Peter", date(2023, 5, 28), &["linux", "til"]),
        article("sigur-ros", "Review: Sigur Rós & friends", date(2022, 9, 21), &["Sigur Rós", "music"]),
    ];
    let mut base = site_context(&articles);
    base.insert("ASSET_URL", Value::from("css/style.min.css"));

    println!("\n== Render page-level templates");
    let pages = [
        ("article.html.j2", "article"),
        ("review.html.j2", "article"),
        ("page.html.j2", "page"),
        ("index.html.j2", ""),
        ("archives.html.j2", ""),
        ("period_archives.html.j2", ""),
        ("tags.html.j2", ""),
        ("tag.html.j2", "tag"),
        ("categories.html.j2", ""),
        ("category.html.j2", "category"),
        ("drafts.html.j2", ""),
        ("author.html.j2", "author"),
    ];
    let out_dir = PathBuf::from("out");
    fs::create_dir_all(&out_dir)?;
    for (name, extra) in pages {
        let mut ctx = base.clone();
        // What Asguard would provide in place of Jinja2's private template name.
        ctx.insert("template_name", Value::from(name));
        // Pelican's output path for the page being rendered.
        ctx.insert("output_file", Value::from(format!("{}.html", name.trim_end_matches(".html.j2"))));
        match extra {
            "article" => {
                ctx.insert("article", articles[1].clone());
            }
            "page" => {
                ctx.insert("page", articles[0].clone());
            }
            "tag" => {
                ctx.insert("tag", tag("linux"));
            }
            "category" => {
                ctx.insert("category", tag("home & garden"));
            }
            "author" => {
                ctx.insert("author", Value::from("Duncan Lock"));
            }
            _ => {}
        }
        let result = env.get_template(name).and_then(|t| t.render(Value::from(ctx)));
        match result {
            Ok(html) => {
                let doubled = html.matches("&amp;amp;").count() + html.matches("&lt;span").count()
                    + html.matches("&lt;p&gt;").count() + html.matches("&lt;svg").count();
                println!(
                    "OK    {name}: {} bytes{}",
                    html.len(),
                    if doubled > 0 { format!(", {doubled} double-escaped fragments") } else { String::new() }
                );
                fs::write(out_dir.join(name.trim_end_matches(".j2")), html)?;
            }
            Err(e) => {
                let info = e.display_debug_info().to_string();
                let snippet: Vec<&str> = info.lines().filter(|l| l.contains('>') || l.contains("i ")).take(3).collect();
                println!("ERROR {name}: {}\n      {}", describe(&e), snippet.join("\n      "));
            }
        }
    }
    Ok(())
}

/// The minimal edits that make `blueprint` run in MiniJinja: (file, from, to, why).
/// Together with stripping `{% assets %}`, this list is the port.
const PORT_REWRITES: &[(&str, &str, &str, &str)] = &[
    (
        "base.html.j2",
        "self._TemplateReference__context.name",
        "template_name",
        "Jinja2-private template name; Asguard passes the layout name",
    ),
];

/// The error and its chain, on one line, with the template and line.
fn describe(e: &Error) -> String {
    let mut s = format!("{e}");
    let mut source = std::error::Error::source(e);
    while let Some(inner) = source {
        s.push_str(&format!(" <- {inner}"));
        source = inner.source();
    }
    s
}

/// Replace `{% assets ... %}BODY{% endassets %}` with BODY.
fn strip_assets_tag(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(start) = rest.find("{% assets") {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let Some(open_end) = after.find("%}") else { break };
        let body = &after[open_end + 2..];
        let Some(close) = body.find("{% endassets %}") else { break };
        out.push_str(&body[..close]);
        rest = &body[close + "{% endassets %}".len()..];
    }
    out.push_str(rest);
    out
}
