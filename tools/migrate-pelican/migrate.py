#!/usr/bin/env python3
"""Convert duncanlock.net from Pelican to Asguard, in place (issue #11).

A throwaway script, run once on a branch of the site repository:

    python3 -I tools/migrate-pelican/migrate.py SITE_DIR --theme themes/blueprint

and later, for Pages written in Pelican's format since:

    python3 -I tools/migrate-pelican/migrate.py SITE_DIR --only content/posts/tech/new.adoc

SITE_DIR is the site repository: it holds `pelicanconf.py` and `content/`.
The script rewrites the AsciiDoc in `content/` (plan v5 §0, Content
migration), copies the two includes from outside the repository into
`content/includes/`, adds `content/posts/_attributes.adoc` and `site.toml`,
and copies the theme into `themes/`. It refuses to run when `site.toml`
already exists, so it's never applied twice.

It changes only Pelican-isms: metadata keys, `{filename}` links, `{static}`
paths, `{slug}` references and the header's shape. Verbatim blocks
(listing, literal, passthrough, comment) are left alone, because the
Pelican syntax in them is content, in posts about Pelican.

Standard library only.
"""

from __future__ import annotations

import argparse
import datetime as dt
import html
import posixpath
import re
import shutil
import sys
import unicodedata
from pathlib import Path
from zoneinfo import ZoneInfo

TIME_ZONE = ZoneInfo("America/Vancouver")

# Folders under content/ that aren't Pages, or aren't converted.
SKIP_FOLDERS = {"includes", "stats", "data", "vectors", "draft-posts", "extras", "files", "images"}

# Pelican keys that keep their meaning under a new name.
RENAMED = {
    "slug": "page-slug",
    "tags": "page-tags",
    "series": "page-series",
    "summary": "description",
    "meta_description": "description",
    "modified": "revdate",
}

# The theme's own keys get the `page-` prefix, so layouts see them.
THEME_KEYS = {
    "artist",
    "venue",
    "rating",
    "setlist",
    "thumbnail",
    "homepage",
    "github",
    "extra_css",
    "schema",
    "figure_numbers",
}

DATE_KEYS = {"date", "created", "modified", "updated"}

# Attributes that are always defined: Asciidoctor's built-in ones that a
# body might use, and the entries this script writes.
BUILT_IN_ATTRIBUTES = {
    # Character replacements.
    "empty", "blank", "sp", "nbsp", "zwsp", "wj", "apos", "quot", "lsquo", "rsquo",
    "ldquo", "rdquo", "deg", "plus", "brvbar", "vbar", "amp", "lt", "gt", "startsb",
    "endsb", "caret", "asterisk", "tilde", "backslash", "backtick", "two-colons",
    "two-semicolons", "cpp", "pp", "cxx",
    # Document attributes.
    "author", "authors", "email", "firstname", "middlename", "lastname", "authorinitials",
    "revnumber", "revdate", "revremark", "doctitle", "docname", "docdir", "docfile",
    "docfilesuffix", "doctype", "backend", "basebackend", "outfilesuffix", "docdate",
    "doctime", "docyear", "docdatetime", "localdate", "localtime", "localyear",
    "localdatetime", "imagesdir", "iconsdir", "user-home", "description", "keywords",
    # Written by this script.
    "page-pubdate", "page-gigdate", "page-draftdate", "page-aliases", "page-category",
    "page-draft", "page-unlisted", "page-layout", "highlight-style",
}

# An attribute reference, such as `{name}`, that isn't escaped.
ATTRIBUTE_REFERENCE = re.compile(r"(?<!\\)\{([\w][\w-]*)\}")

# Includes that read outside the repository: copied in as snapshots.
OUTSIDE_INCLUDES = {
    "/home/duncan/Projects/dillo-reader-mode-css/simple-readability.css": "simple-readability.css",
    "/home/duncan/bin/update-eget.sh": "update-eget.sh",
}

ATTRIBUTE_ENTRY = re.compile(r"^:([\w-]+!?):(?:[ \t]+(.*?))?[ \t]*$")
VERBATIM_DELIMITER = re.compile(r"^(-{4,}|\.{4,}|\+{4,}|/{4,}|```.*)$")
# `{static}` pointing at a Page is a link to it: Pelican linked the HTML.
# Without `link:`, AsciiDoc never made it a link, and it showed as text.
STATIC_PAGE_LINK = re.compile(r"(?:link:(?:\+\+)?)?\{static\}(/[^\[\s+]+\.adoc)(?:\+\+)?\[")
FILENAME_LINK = re.compile(r"link:(\+\+)?\{filename\}([^\[\s+]+?)(?:\+\+)?\[")
STATIC_TARGET = re.compile(r"(image::|image:|link:|link=)\{static\}(/[^\[\]\s,\"]*)")
STATIC_IN_PASS = re.compile(r"link:\+\+\{static\}(/[^+\s]*)\+\+\[")
DATE = re.compile(
    r"^(\d{4})-(\d{1,2})-(\d{1,2})[ T](\d{1,2}):(\d{2})(?::(\d{2}))?\s*T?(Z|[+-]\d{2}:?\d{2})?$"
)


class Report:
    """What the script did, and what needs a person."""

    def __init__(self) -> None:
        self.counts: dict[str, int] = {}
        self.problems: list[str] = []
        # Each included file, and the Page that includes it.
        self.includers: dict[Path, Path] = {}
        # Every attribute name something defines, so references to others
        # can be escaped.
        self.defined: set[str] = set(BUILT_IN_ATTRIBUTES)

    def count(self, what: str, n: int = 1) -> None:
        self.counts[what] = self.counts.get(what, 0) + n

    def problem(self, page: Path, message: str) -> None:
        self.problems.append(f"{page}: {message}")


def normalise_date(value: str) -> str:
    """`YYYY-MM-DD HH:MM:SS±HH:MM`, filling in a missing offset from the
    site's time zone at that date."""
    match = DATE.match(value.strip())
    if not match:
        raise ValueError(f"not a date: {value!r}")
    year, month, day, hour, minute, second, offset = match.groups()
    local = dt.datetime(int(year), int(month), int(day), int(hour), int(minute), int(second or 0))
    if offset is None:
        text = local.replace(tzinfo=TIME_ZONE).strftime("%z")
    elif offset == "Z":
        text = "+0000"
    else:
        text = offset.replace(":", "")
    return f"{local:%Y-%m-%d %H:%M:%S}{text[:3]}:{text[3:]}"


def old_url(date: str, slug: str) -> str:
    """Pelican's ARTICLE_URL, `blog/{date:%Y}/{date:%m}/{date:%d}/{slug}/`,
    from the date as written."""
    match = DATE.match(date.strip())
    assert match, date
    year, month, day = match.groups()[:3]
    return f"/blog/{year}/{int(month):02}/{int(day):02}/{slug}/"


def split_leading(lines: list[str]) -> tuple[list[str], list[str]]:
    """The leading block (title, attribute entries, blank lines) and the
    rest of the file."""
    end = 0
    for i, line in enumerate(lines):
        if line.strip() == "" or line.startswith("= ") or ATTRIBUTE_ENTRY.match(line):
            end = i + 1
        else:
            break
    return lines[:end], lines[end:]


def convert_header(
    page: Path, rel: Path, leading: list[str], report: Report
) -> tuple[list[str], list[str]] | None:
    """The new header, and the leading lines that stay in the body
    (footnote definitions). `None` when the file has no metadata."""
    title = None
    entries: list[tuple[str, str]] = []
    body: list[str] = []
    for line in leading:
        if line.startswith("= "):
            title = line[2:].strip()
            continue
        match = ATTRIBUTE_ENTRY.match(line)
        if match is None:
            if body:
                body.append(line)
            continue
        name, value = match.group(1), match.group(2) or ""
        if name.startswith("fn-"):
            body.append(line)
        else:
            entries.append((name, value))
    meta = dict(entries)
    if title is None:
        title = meta.get("title")
    if title is None:
        report.problem(rel, "no title; left as it is")
        return None

    review = meta.get("template") == "review"
    published = meta.get("status") not in ("draft", "hidden")
    has_modified = "modified" in meta
    header = [f"= {title}"]
    for name, value in entries:
        if name in DATE_KEYS and value.strip():
            try:
                value = normalise_date(value)
            except ValueError as err:
                report.problem(rel, str(err))
        if name == "title":
            continue
        if name == "date":
            header.append(f":page-{'gigdate' if review else 'pubdate'}: {value}")
            if review and published:
                header.append(f":page-aliases: {old_url(meta['date'], meta['slug'])}")
                report.count("review aliases")
        elif name == "created":
            header.append(f":page-{'pubdate' if review else 'draftdate'}: {value}")
        elif name == "updated" and not has_modified:
            header.append(f":revdate: {value}")
        elif name == "category":
            if value.strip() == page.parent.name:
                report.count("categories dropped (same as folder)")
            else:
                header.append(f":page-category: {value}")
                report.count("categories kept as page-category")
        elif name == "status":
            if value == "draft":
                header.append(":page-draft:")
            elif value == "hidden":
                header.append(":page-unlisted:")
            elif value != "published":
                report.problem(rel, f"unknown status {value!r}; dropped")
        elif name == "template":
            header.append(f":page-layout: {value}")
        elif name in RENAMED:
            header.append(f":{RENAMED[name]}: {value}".rstrip())
        elif name in THEME_KEYS:
            if name == "thumbnail":
                value = value.replace("{static}", "")
            header.append(f":page-{name}: {value}".rstrip())
        else:
            header.append(f":{name}: {value}".rstrip())
    while body and body[0].strip() == "":
        body.pop(0)
    while body and body[-1].strip() == "":
        body.pop()
    return header, body


def relative_target(page: Path, target: str, content: Path) -> str:
    """A Pelican `{filename}` target as a path relative to the folder of the
    file being converted. Asguard resolves an xref from the file it's written
    in, so in a Partial that's the Partial's folder, not the including Page's."""
    here = page.parent.relative_to(content).as_posix()
    if target.startswith("/"):
        absolute = target.lstrip("/")
    else:
        absolute = posixpath.normpath(posixpath.join(here, target))
    return posixpath.relpath(absolute, here)


def convert_body(page: Path, rel: Path, lines: list[str], content: Path, report: Report) -> list[str]:
    out: list[str] = []
    delimiter = None
    for line in lines:
        stripped = line.rstrip()
        # Includes are preprocessed everywhere, even in verbatim blocks.
        if stripped.startswith("include::"):
            out.append(convert_include(page, rel, stripped, content, report))
            continue
        if delimiter is not None:
            if stripped == delimiter or (delimiter.startswith("```") and stripped == "```"):
                delimiter = None
            out.append(line)
            continue
        if VERBATIM_DELIMITER.match(stripped):
            delimiter = stripped
            out.append(line)
            continue
        out.append(convert_line(page, rel, line, content, report))
    return out


def convert_line(page: Path, rel: Path, line: str, content: Path, report: Report) -> str:
    def filename_link(match: re.Match[str]) -> str:
        target = relative_target(page, match.group(2), content)
        if not (page.parent / target).is_file():
            report.problem(rel, f"xref target {target} doesn't exist")
        if " " in target:
            report.problem(rel, f"xref target {target} has a space")
        report.count("{filename} links to xref")
        return f"xref:{target}["

    line = FILENAME_LINK.sub(filename_link, line)

    def static_page_link(match: re.Match[str]) -> str:
        target = relative_target(page, match.group(1), content)
        if not (page.parent / target).is_file():
            report.problem(rel, f"xref target {target} doesn't exist")
        report.count("{static} links to Pages to xref")
        return f"xref:{target}["

    line = STATIC_PAGE_LINK.sub(static_page_link, line)

    def static_link(match: re.Match[str]) -> str:
        check_static(rel, match.group(1), content, report)
        return f"link:++{match.group(1)}++["

    line = STATIC_IN_PASS.sub(static_link, line)

    def static_target(match: re.Match[str]) -> str:
        check_static(rel, match.group(2), content, report)
        return match.group(1) + match.group(2)

    line = STATIC_TARGET.sub(static_target, line)
    # What's left is prose about Pelican: keep it as text.
    if "{static}" in line or "{filename}" in line:
        report.count("Pelican references escaped in prose")
        line = re.sub(r"(?<!\\)\{(static|filename)\}", r"\\{\1}", line)
    if "{slug}" in line:
        report.count("{slug} to {page-slug}")
        line = line.replace("{slug}", "{page-slug}")

    # A reference to an attribute nothing defines is meant literally, as in
    # `make -j {num_threads}`: Pelican showed it as written. Escape it, so
    # Asguard shows it too, without a `missing-attribute` warning.
    def undefined(match: re.Match[str]) -> str:
        if match.group(1) in report.defined:
            return match.group(0)
        report.count("undefined attribute references escaped")
        return "\\" + match.group(0)

    return ATTRIBUTE_REFERENCE.sub(undefined, line)


def check_static(rel: Path, url: str, content: Path, report: Report) -> None:
    report.count("{static} paths made root-relative")
    path = url.split("#")[0].split("?")[0]
    # `{page-slug}` is filled in per page; check those after conversion.
    if "{" not in path and not (content / path.lstrip("/")).exists():
        report.problem(rel, f"{url} isn't a file in the Content Folder")


def convert_include(page: Path, rel: Path, line: str, content: Path, report: Report) -> str:
    match = re.match(r"include::([^\[]+)\[(.*)\]$", line)
    if match is None:
        return line
    target, attrs = match.groups()
    if target in OUTSIDE_INCLUDES:
        # Next to the Partial that includes it, or with the Page's Partials.
        folder = page.parent if rel.parts[0] == "includes" else content / "includes" / "posts" / page.stem
        snapshot = folder / OUTSIDE_INCLUDES[target]
        snapshot.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(Path(target).resolve(), snapshot)
        report.count("outside includes copied in")
        target = posixpath.relpath(
            snapshot.relative_to(content).as_posix(), page.parent.relative_to(content).as_posix()
        )
    target = target.replace("{slug}", "{page-slug}")
    slug = page_slug(report.includers.get(page, page))
    resolved = (page.parent / target.replace("{page-slug}", slug)).resolve()
    report.includers.setdefault(resolved, page)
    if "{page-slug}" in target and not attrs:
        if not resolved.is_file():
            attrs = "opts=optional"
            report.count("missing includes made optional")
    return f"include::{target}[{attrs}]"


def page_slug(page: Path) -> str:
    match = re.search(r"^:(?:page-)?slug:[ \t]*(\S+)", page.read_text(), re.M)
    return match.group(1) if match else page.stem


def convert_page(page: Path, content: Path, report: Report) -> None:
    rel = page.relative_to(content)
    text = page.read_text()
    lines = text.split("\n")
    leading, rest = split_leading(lines)
    converted = convert_header(page, rel, leading, report)
    if converted is None:
        return
    header, leading_body = converted
    body = leading_body + ([""] if leading_body else []) + rest
    # `{slug}` in include targets needs the slug, so read it before writing.
    new = header + [""] + convert_body(page, rel, body, content, report)
    page.write_text("\n".join(new))
    report.count("Pages converted")


def pelican_slugify(value: str) -> str:
    """Pelican's default `slugify`, as it made slugs from titles."""
    value = unicodedata.normalize("NFKD", value).encode("ascii", "ignore").decode("ascii")
    value = re.sub(r"[^\w\s-]", "", value).strip().lower()
    return re.sub(r"[-\s]+", "-", value)


def convert_html_page(page: Path, content: Path, report: Report) -> None:
    """A raw HTML Page, such as `pages/cv.html`, as an AsciiDoc Page.

    Pelican's HTML reader put the `<body>` into the theme's page layout, took
    the title from `<title>` and the slug from the title. The new Page wraps
    the body in a passthrough block, so it gets the layout and keeps its
    URL (decided in #13).
    """
    rel = page.relative_to(content)
    text = page.read_text()
    title = re.search(r"<title>(.*?)</title>", text, re.S | re.I)
    body = re.search(r"<body[^>]*>(.*)</body>", text, re.S | re.I)
    if not title or not body:
        report.problem(rel, "no <title> or <body>, so it isn't converted")
        return
    if re.search(r"^\+\+\+\+\s*$", body.group(1), re.M):
        report.problem(rel, "its body has a `++++` line, so it can't be a passthrough block")
        return
    title_text = " ".join(html.unescape(title.group(1)).split())
    header = [f"= {title_text}", f":page-slug: {pelican_slugify(title_text)}"]
    description = re.search(
        r"<meta\s+name=\"description\"\s+content=\"(.*?)\"\s*/?>", text, re.S | re.I
    )
    if description:
        header.append(f":description: {' '.join(html.unescape(description.group(1)).split())}")
    lines = header + ["", "++++", body.group(1).strip("\n"), "++++", ""]
    page.with_suffix(".adoc").write_text("\n".join(lines))
    page.unlink()
    report.count("HTML Pages converted")


SITE_TOML = '''# Converted from pelicanconf.py and publishconf.py by
# tools/migrate-pelican/migrate.py in the Asguard repository (issue #11).
title = "duncan\\u00ADlock\\u00AD.net"
url = "http://duncanlock.test"
timezone = "America/Vancouver"
author = "Duncan Lock"
theme = "themes/blueprint"
# blueprint's CSS was written for Asciidoctor's html5s markup.
html_variant = "semantic"
# Not `output/`, which Pelican writes until the cutover.
output = "output-asguard"
static = ["images", "extras", "files"]
partials = ["includes"]
# Pelican's URLs: `/pages/{slug}.html`, and EXTRA_PATH_METADATA's remaps.
url_style = "html"
# Pelican published none of these. The includes' snapshots of outside
# files are read by Pages, not published.
ignore = ["stats", "data", "vectors", "*.gnumeric", "includes/**/*.css", "includes/**/*.sh"]

[static_urls]
"extras/" = "/"
"extras/keybase.txt" = "/.well-known/keybase.txt"

[attributes]
highlight-style = "one-dark-pro"

[extra]
site_title = "Duncan Locks personal site"
description = "Duncan Locks personal site. Includes my blog, colitis resources, SCD recipes, portfolio and CV/Resume."
domain = "duncanlock.net"
copyright_from = 1998
page_schema = "article"
open_graph = true
dublin_core = true
theme_switcher = true
categories_on_menu = true
index_templates = { til = "minimal" }
twitter = { card = true, username = "duncanlock", account_id = "1512952557" }

[extra.colophon]
title = "About"
content = """<a href="/pages/duncan-locks-resume.html">
<img class="icon" loading="lazy" src="/images/icons/hm_vertical_nobox_white-simplified.svg" alt="Human Made" width="51" height="100" />
<img class="icon right" loading="lazy" src="/images/icons/carbon_neutral_vertical_white-simplified.svg" alt="Carbon Neutral" width="72" height="100" />

Designed, built, drawn, written <span class="amp">&amp;</span> © 1998-2024 Duncan Lock - a human! No AI or Machine Generated works are included in this website - it's all just me!

I'm an adaptable, enthusiastic senior software developer <span class="amp">&amp;</span> writer, with broad experience and an artistic background. Strong graphical communication, design, creative
<span class="amp">&amp;</span> problem solving
skills &mdash; and an eye for detail.</a>
"""

[extra.links]
site = [
  { label = "Home", icon = "home", url = "/" },
  { label = "Archives", icon = "archive", url = "/blog/" },
  { label = "Tags", icon = "tags", url = "/tags.html" },
  { label = "E-Numbers", icon = "enumbers", url = "/pages/e-numbers-food-additives.html" },
  { label = "Site Stats", icon = "stats", url = "/pages/stats.html" },
]
other = [
  { label = "CV/Resume", icon = "resume", url = "/pages/duncan-locks-resume.html" },
  { label = "LinkedIn", icon = "linkedin", url = "https://www.linkedin.com/in/duncanlock/" },
  { label = "Blogroll & Links", icon = "globe", url = "/pages/blogroll-links.html" },
]
social = [
  { label = "Mastodon", icon = "mastodon", url = "https://cosocial.ca/@duncanlock" },
  { label = "GitHub", icon = "github", url = "https://github.com/dflock" },
  { label = "Stack Overflow", icon = "stack", url = "https://stackoverflow.com/users/259698/duncan-lock" },
  { label = "Twitter", icon = "twitter", url = "https://twitter.com/duncanlock" },
]
header = [
  { label = "til", icon = "tag", url = "/tag/til.html" },
]

[profiles.publish]
url = "https://duncanlock.net"

[profiles.publish.extra]
feeds = { atom = "feeds/all.atom.xml", rss = "feeds/all.rss.xml" }
'''

POSTS_ATTRIBUTES = """// Pelican gave posts its `article` template. Gig reviews set their own
// :page-layout: review, which wins over this.
:page-layout: article
"""


def defined_attributes(content: Path) -> set[str]:
    """Every attribute name an entry in the content defines, under its new
    name, plus the built-in ones."""
    defined = set(BUILT_IN_ATTRIBUTES)
    defined |= set(RENAMED.values()) | {f"page-{key}" for key in THEME_KEYS}
    for path in content.rglob("*.adoc"):
        for line in path.read_text(errors="replace").split("\n"):
            match = ATTRIBUTE_ENTRY.match(line)
            if match:
                defined.add(match.group(1).rstrip("!"))
    return defined


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("site", type=Path, help="the site repository")
    parser.add_argument("--theme", type=Path, help="a theme folder to copy into the site's themes/")
    parser.add_argument(
        "--only",
        type=Path,
        nargs="+",
        metavar="PAGE",
        help="convert only these Pages (.adoc or raw .html), in an already converted site",
    )
    args = parser.parse_args()
    site: Path = args.site.resolve()
    content = site / "content"
    if args.only:
        report = Report()
        report.defined = defined_attributes(content)
        for page in args.only:
            if page.suffix == ".html":
                convert_html_page(page.resolve(), content, report)
            else:
                convert_page(page.resolve(), content, report)
        print_report(report)
        return 0
    if (site / "site.toml").exists():
        print(f"{site / 'site.toml'} exists: this site is already converted", file=sys.stderr)
        return 1
    if not content.is_dir():
        print(f"{content} isn't a folder", file=sys.stderr)
        return 1

    report = Report()
    report.defined = defined_attributes(content)
    pages = sorted(
        path
        for path in content.rglob("*.adoc")
        if path.relative_to(content).parts[0] not in SKIP_FOLDERS
    )
    for page in pages:
        convert_page(page, content, report)
    for page in sorted((content / "pages").glob("*.html")):
        convert_html_page(page, content, report)
    # Partials have no header, but their bodies have the same Pelican-isms.
    for partial in sorted((content / "includes").rglob("*.adoc")):
        rel = partial.relative_to(content)
        lines = partial.read_text().split("\n")
        partial.write_text("\n".join(convert_body(partial, rel, lines, content, report)))
        report.count("Partials converted")

    (content / "posts" / "_attributes.adoc").write_text(POSTS_ATTRIBUTES)
    (site / "site.toml").write_text(SITE_TOML)
    if args.theme:
        target = site / "themes" / args.theme.name
        shutil.copytree(args.theme, target)
        report.count("theme copied")

    print_report(report)
    return 0


def print_report(report: Report) -> None:
    for what, n in sorted(report.counts.items()):
        print(f"{n:5}  {what}")
    if report.problems:
        print("\nNeeds a look:")
        for problem in report.problems:
            print(f"  {problem}")


if __name__ == "__main__":
    sys.exit(main())
