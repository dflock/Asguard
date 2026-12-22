"""Pelican's slug code, copied verbatim for checking slugs outside Pelican.

Source: Pelican 4.11.0 (https://github.com/getpelican/pelican), the version in
duncanlock.net's uv.lock, licensed under the GNU Affero General Public License
v3. Copied from:

- pelican/utils.py: `slugify` (lines 247–291)
- pelican/settings.py: `DEFAULT_CONFIG["SLUG_REGEX_SUBSTITUTIONS"]` (lines 162–167)
- pelican/readers.py: `ensure_metadata_list` (lines 62–79), how `:tags:` is split

Only the imports are added. The function bodies are unchanged.

How Pelican calls it (pelican/urlwrappers.py, `URLWrapper.slug`): a Tag or
Category uses `TAG_REGEX_SUBSTITUTIONS` / `CATEGORY_REGEX_SUBSTITUTIONS` if set,
otherwise `SLUG_REGEX_SUBSTITUTIONS`, with `SLUGIFY_PRESERVE_CASE` and
`SLUGIFY_USE_UNICODE` (both False by default). duncanlock.net sets none of
these, so every Tag, Category and generated slug is
`slugify(name, regex_subs=SLUG_REGEX_SUBSTITUTIONS)`.
"""

import re
from collections import OrderedDict
from collections.abc import Iterable

from markupsafe import Markup

# pelican/settings.py, DEFAULT_CONFIG
SLUG_REGEX_SUBSTITUTIONS = [
    (r"[^\w\s-]", ""),  # remove non-alphabetical/whitespace/'-' chars
    (r"(?u)\A\s*", ""),  # strip leading whitespace
    (r"(?u)\s*\Z", ""),  # strip trailing whitespace
    (r"[-\s]+", "-"),  # reduce multiple whitespace or '-' to single '-'
]


# pelican/utils.py
def slugify(
    value: str,
    regex_subs: Iterable[tuple[str, str]] = (),
    preserve_case: bool = False,
    use_unicode: bool = False,
) -> str:
    """
    Normalizes string, converts to lowercase, removes non-alpha characters,
    and converts spaces to hyphens.

    Took from Django sources.

    For a set of sensible default regex substitutions to pass to regex_subs
    look into pelican.settings.DEFAULT_CONFIG['SLUG_REGEX_SUBSTITUTIONS'].
    """

    import unicodedata

    import unidecode

    def normalize_unicode(text: str) -> str:
        # normalize text by compatibility composition
        # see: https://en.wikipedia.org/wiki/Unicode_equivalence
        return unicodedata.normalize("NFKC", text)

    # strip tags from value
    value = Markup(value).striptags()

    # normalization
    value = normalize_unicode(value)

    if not use_unicode:
        # ASCII-fy
        value = unidecode.unidecode(value)

    # perform regex substitutions
    for src, dst in regex_subs:
        value = re.sub(
            normalize_unicode(src), normalize_unicode(dst), value, flags=re.IGNORECASE
        )

    if not preserve_case:
        value = value.lower()

    return value.strip()


# pelican/readers.py
def ensure_metadata_list(text):
    """Canonicalize the format of a list of authors or tags.  This works
    the same way as Docutils' "authors" field: if it's already a list,
    those boundaries are preserved; otherwise, it must be a string;
    if the string contains semicolons, it is split on semicolons;
    otherwise, it is split on commas.  This allows you to write
    author lists in either "Jane Doe, John Doe" or "Doe, Jane; Doe, John"
    format.

    Regardless, all list items undergo .strip() before returning, and
    empty items are discarded.
    """
    if isinstance(text, str):
        if ";" in text:
            text = text.split(";")
        else:
            text = text.split(",")

    return list(OrderedDict.fromkeys([v for v in (w.strip() for w in text) if v]))


def pelican_slug(value: str) -> str:
    """What Pelican gives a Tag, Category or title on duncanlock.net."""
    return slugify(value, regex_subs=SLUG_REGEX_SUBSTITUTIONS)
