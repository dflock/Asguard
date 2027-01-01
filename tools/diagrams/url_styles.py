#!/usr/bin/env python3
"""Draw the `url_style` diagrams in `docs/images/` (issue #13).

    python3 -I tools/diagrams/url_styles.py

Builds a toy site once for each style with the release `asguard`, then
draws its Content Folder, its Output Folder and which source went where.
The site's one layout writes each Page's source and URL, so the URLs in
the diagrams are the ones Asguard computed, not worked out here. Run it
again after changing how URLs work.

Standard library only.
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BINARY = ROOT / "target" / "release" / "asguard"
IMAGES = ROOT / "docs" / "images"

# The toy site: a home page, a top-level Page, a folder with an index, a
# Page with its own slug, and a Static File.
CONTENT = {
    "index.adoc": "= Home\n",
    "about.adoc": "= About\n",
    "guide/index.adoc": "= Guide\n",
    "guide/install.adoc": "= Install\n",
    "pages/site_stats.adoc": "= Stats\n:page-slug: stats\n",
    "images/logo.svg": "<svg xmlns='http://www.w3.org/2000/svg'/>\n",
}
LAYOUT = "{{ page.source }}\n{{ page.url }}\n"

STYLES = {
    "indexify": "the default: each Page gets a folder",
    "html": "each Page is a .html file",
    "drop": "the URL has no .html; the server adds it",
}

# Drawing.
ROW = 26
FONT = 14
CHAR = 8.45  # width of one character of the monospace font at FONT px
TOP = 96
LEFT_X = 28
PAGE = "#2563eb"
STATIC = "#7c3aed"
INK = "#1f2937"
MUTED = "#6b7280"


def main() -> int:
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--quiet", "-p", "asguard"],
        cwd=ROOT,
        check=True,
    )
    IMAGES.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for style, note in STYLES.items():
            site = Path(tmp) / style
            mapping = build(site, style)
            svg = draw(style, note, mapping)
            target = IMAGES / f"url-style-{style}.svg"
            target.write_text(svg)
            print(f"wrote {target.relative_to(ROOT)}")
    return 0


def build(site: Path, style: str) -> list[tuple[str, str, str, bool]]:
    """(source, output, URL, is a Page) for each file the build wrote."""
    for path, text in CONTENT.items():
        file = site / "content" / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
    (site / "templates").mkdir(parents=True)
    (site / "templates" / "page.jinja").write_text(LAYOUT)
    (site / "site.toml").write_text(f'title = "Toy"\nurl_style = "{style}"\n')
    result = subprocess.run(
        [str(BINARY), "--site", str(site), "build"], capture_output=True, text=True
    )
    if result.returncode != 0 or result.stderr.strip():
        sys.exit(f"asguard build failed for {style}:\n{result.stderr}")
    output = site / "output"
    mapping = []
    for file in sorted(output.rglob("*")):
        if not file.is_file() or file.name == "acdc-highlight.css":
            continue
        rel = file.relative_to(output).as_posix()
        if file.suffix == ".html":
            source, url = file.read_text().strip().split("\n")
            mapping.append((source, rel, url, True))
        else:
            # A Static File keeps its path (no `[static_urls]` here).
            mapping.append((rel, rel, f"/{rel}", False))
    shutil.rmtree(site)
    return mapping


INDENT = 22


def tree(paths: list[str], root: str) -> list[tuple[int, str, str | None]]:
    """Rows for `paths` under `root`: (depth, name, the path it names, or
    None for a folder). Folders come before files, as in most file
    managers."""
    nested: dict = {}
    for path in paths:
        node = nested
        parts = path.split("/")
        for part in parts[:-1]:
            node = node.setdefault(part + "/", {})
        node[parts[-1]] = path
    rows: list[tuple[int, str, str | None]] = [(0, root, None)]

    def walk(node: dict, depth: int) -> None:
        for key in sorted(node, key=lambda k: (not k.endswith("/"), k)):
            value = node[key]
            if isinstance(value, dict):
                rows.append((depth, key, None))
                walk(value, depth + 1)
            else:
                rows.append((depth, key, value))

    walk(nested, 1)
    return rows


def row_y(row: int) -> float:
    return TOP + row * ROW


def guides(rows: list[tuple[int, str, str | None]], x: float) -> list[str]:
    """Light lines joining each folder to its contents."""
    out = []
    for i, (depth, _, path) in enumerate(rows):
        if path is not None:
            continue
        children = []
        for j in range(i + 1, len(rows)):
            if rows[j][0] <= depth:
                break
            if rows[j][0] == depth + 1:
                children.append(j)
        if not children:
            continue
        gx = x + depth * INDENT + 6
        out.append(
            f'<line x1="{gx}" y1="{row_y(i) + 9}" x2="{gx}" y2="{row_y(children[-1])}" '
            f'stroke="#d1d5db" stroke-width="1.2"/>'
        )
        for j in children:
            out.append(
                f'<line x1="{gx}" y1="{row_y(j)}" x2="{gx + INDENT - 8}" y2="{row_y(j)}" '
                f'stroke="#d1d5db" stroke-width="1.2"/>'
            )
    return out


def draw(style: str, note: str, mapping: list[tuple[str, str, str, bool]]) -> str:
    left = tree([source for source, _, _, _ in mapping], "content/")
    right = tree([output for _, output, _, _ in mapping], "output/")

    def extent(rows: list[tuple[int, str, str | None]]) -> float:
        return max(depth * INDENT + len(name) * CHAR for depth, name, _ in rows)

    right_x = LEFT_X + extent(left) + 140
    url_x = right_x + extent(right) + 40
    url_width = max(len(url) for _, _, url, _ in mapping) * CHAR + 20
    width = int(url_x + url_width + 28)
    height = TOP + max(len(left), len(right)) * ROW + 56

    left_rows = {path: i for i, (_, _, path) in enumerate(left) if path}
    right_rows = {path: i for i, (_, _, path) in enumerate(right) if path}
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}" font-family="ui-monospace, SFMono-Regular, '
        f'Menlo, Consolas, monospace" font-size="{FONT}">',
        f"<title>url_style = {style}</title>",
        f'<rect x="0.5" y="0.5" width="{width - 1}" height="{height - 1}" rx="10" '
        f'fill="#ffffff" stroke="#d1d5db"/>',
        f'<text x="{LEFT_X}" y="36" font-size="17" font-weight="700" fill="{INK}">'
        f'url_style = "{style}"</text>',
        f'<text x="{LEFT_X}" y="58" fill="{MUTED}" font-family="system-ui, sans-serif">'
        f"{escape(note)}</text>",
        f'<text x="{url_x}" y="{row_y(0) + 5}" fill="{MUTED}" font-weight="700">URL</text>',
    ]
    out += guides(left, LEFT_X) + guides(right, right_x)
    for source, output, url, is_page in mapping:
        colour = PAGE if is_page else STATIC
        row_left, row_right = left_rows[source], right_rows[output]
        depth_left, name_left, _ = left[row_left]
        depth_right, name_right, _ = right[row_right]
        x1 = LEFT_X + depth_left * INDENT + len(name_left) * CHAR + 10
        x2 = right_x + depth_right * INDENT - 6
        y1, y2 = row_y(row_left), row_y(row_right)
        middle = (x1 + x2) / 2
        out.append(
            f'<path d="M{x1:.1f},{y1} C{middle:.1f},{y1} {middle:.1f},{y2} {x2:.1f},{y2}" '
            f'fill="none" stroke="{colour}" stroke-width="1.6" opacity="0.7" '
            f'marker-end="url(#arrow-{"page" if is_page else "static"})"/>'
        )
        end = right_x + depth_right * INDENT + len(name_right) * CHAR + 8
        out.append(
            f'<line x1="{end:.1f}" y1="{y2}" x2="{url_x - 10}" y2="{y2}" stroke="#e5e7eb" '
            f'stroke-dasharray="2 4"/>'
        )
        out.append(
            f'<rect x="{url_x - 6}" y="{y2 - 12}" width="{len(url) * CHAR + 12:.1f}" '
            f'height="22" rx="5" fill="{colour}" fill-opacity="0.09"/>'
        )
        out.append(f'<text x="{url_x}" y="{y2 + 5}" fill="{colour}">{escape(url)}</text>')
    for x, rows in ((LEFT_X, left), (right_x, right)):
        for i, (depth, name, path) in enumerate(rows):
            style_attr = f' font-weight="700" fill="{INK}"' if path is None else ' fill="#374151"'
            out.append(
                f'<text x="{x + depth * INDENT}" y="{row_y(i) + 5}"{style_attr}>'
                f"{escape(name)}</text>"
            )
    legend_y = height - 22
    out += [
        f'<circle cx="{LEFT_X + 5}" cy="{legend_y - 4}" r="5" fill="{PAGE}"/>',
        f'<text x="{LEFT_X + 16}" y="{legend_y}" fill="{MUTED}" '
        f'font-family="system-ui, sans-serif">Page</text>',
        f'<circle cx="{LEFT_X + 75}" cy="{legend_y - 4}" r="5" fill="{STATIC}"/>',
        f'<text x="{LEFT_X + 86}" y="{legend_y}" fill="{MUTED}" '
        f'font-family="system-ui, sans-serif">Static File</text>',
        "<defs>",
    ]
    for name, colour in (("page", PAGE), ("static", STATIC)):
        out.append(
            f'<marker id="arrow-{name}" viewBox="0 0 10 10" refX="9" refY="5" '
            f'markerWidth="7" markerHeight="7" orient="auto-start-reverse">'
            f'<path d="M0,0 L10,5 L0,10 z" fill="{colour}"/></marker>'
        )
    out += ["</defs>", "</svg>", ""]
    return "\n".join(out)


if __name__ == "__main__":
    sys.exit(main())
