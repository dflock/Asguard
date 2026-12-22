# /// script
# requires-python = ">=3.12"
# dependencies = ["unidecode==1.4.0", "markupsafe==3.0.2"]
# ///
"""Print Pelican's slug for each phrase, and optionally compare it with the
Rust candidates in the spike.

    uv run harness.py                      # phrases.txt: phrase → Pelican slug
    uv run harness.py my-phrases.txt       # any file, one phrase per line
    uv run harness.py --compare            # add the Rust `slug` crate, and
                                           # Asguard's Pelican-rules function
    uv run harness.py --diff               # --compare, differing rows only
    uv run harness.py --check              # compare with expected.tsv; exit 1
                                           # on any difference
    uv run harness.py --write-expected     # regenerate expected.tsv

Lines starting with `#` and blank lines in the phrase file are skipped. The
Rust columns need the spike's `slugs` binary:
`cargo build --release --bin slugs` in `spike/`.
"""

import argparse
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from pelican_slugify import pelican_slug  # noqa: E402

RUST = HERE.parent / "target" / "release" / "slugs"


def read_phrases(path: Path) -> list[str]:
    return [
        line.rstrip("\n")
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.startswith("#")
    ]


def rust_slugs(phrases: list[str], crate: str) -> list[str]:
    if not RUST.exists():
        sys.exit(f"{RUST} not found: run `cargo build --release --bin slugs` in spike/")
    env = dict(os.environ, SLUG_CRATE=crate)
    out = subprocess.run(
        [RUST], input="\n".join(phrases) + "\n", capture_output=True, text=True,
        env=env, check=True,
    ).stdout
    return out.splitlines()


def table(rows: list[list[str]], header: list[str]) -> None:
    widths = [max(len(r[i]) for r in rows + [header]) for i in range(len(header))]
    for row in [header] + rows:
        print("  ".join(cell.ljust(w) for cell, w in zip(row, widths)).rstrip())


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("phrases", nargs="?", default=HERE / "phrases.txt", type=Path)
    ap.add_argument("--compare", action="store_true")
    ap.add_argument("--diff", action="store_true")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--write-expected", action="store_true")
    args = ap.parse_args()

    phrases = read_phrases(args.phrases)
    pelican = [pelican_slug(p) for p in phrases]
    expected_path = HERE / "expected.tsv"

    if args.write_expected:
        expected_path.write_text(
            "".join(f"{p}\t{s}\n" for p, s in zip(phrases, pelican)), encoding="utf-8"
        )
        print(f"wrote {len(phrases)} rows to {expected_path.name}")
        return 0

    if args.check:
        expected = dict(
            line.split("\t", 1) for line in expected_path.read_text(encoding="utf-8").splitlines()
        )
        bad = [(p, expected.get(p), s) for p, s in zip(phrases, pelican) if expected.get(p) != s]
        for p, e, s in bad:
            print(f"DIFF {p!r}: expected {e!r}, got {s!r}")
        print(f"{len(phrases) - len(bad)} of {len(phrases)} match expected.tsv")
        return 1 if bad else 0

    if args.compare or args.diff:
        crate = rust_slugs(phrases, "slug")
        ours = rust_slugs(phrases, "pelican-steps")
        rows = [
            [p, s, c, o]
            for p, s, c, o in zip(phrases, pelican, crate, ours)
            if not args.diff or not (s == c == o)
        ]
        table(rows, ["phrase", "pelican", "slug crate", "pelican rules + deunicode"])
        same = sum(1 for s, c in zip(pelican, crate) if s == c)
        print(f"\nslug crate matches Pelican on {same} of {len(phrases)} phrases")
        return 0

    table([[p, s] for p, s in zip(phrases, pelican)], ["phrase", "pelican"])
    return 0


if __name__ == "__main__":
    sys.exit(main())
