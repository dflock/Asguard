# U2: Ask about compact storage for parses with extensions

**Type:** upstream conversation (no Asguard code) · **When:** Post-v1, when the site first needs site macros

## Why

#617's compact storage is used only when `options.extensions.is_none()`. v1 parses without a registry, now that #14 uses the conversion-time resolver. Site macros will need one, and then Asguard pays about 1.7× the memory (1,064 MiB versus 631 MiB for 14,140 pages, 2026-12-20).

## Steps

- Ask whether direct storage after an extension session finishes editing is planned, before drafting an issue.
- Include S5's render timing if the slowdown is real.
- Cite the measurements in `spike/RESULTS.md` §12.
