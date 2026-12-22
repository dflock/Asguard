# U2: Ask about compact storage for parses with extensions

**Type:** upstream conversation (no Asguard code) · **When:** Post-v1, when the site first needs site macros

## Why

#617's compact storage is used only when `options.extensions.is_none()`. v1 parses without a registry, now that #14 uses the conversion-time resolver. Site macros will need one, and then Asguard pays about 1.7× the memory (1,064 MiB versus 631 MiB for 14,140 pages, 2026-12-20).

## Steps

- Ask whether direct storage after an extension session finishes editing is planned, before drafting an issue.
- Include S5's timings (`spike/RESULTS.md` §19). At 14,000 pages a registry makes parsing about 17% slower (1.34 s → 1.57 s), rendering about 18% slower (1.35 s → 1.59 s) and memory 81% higher (545 MiB → 988 MiB). An empty registry costs the same as one with a no-op normalizer.
- Ask whether a registry with no tree-editing extensions could keep compact storage.
- Cite the measurements in `spike/RESULTS.md` §12, §15 and §19.
