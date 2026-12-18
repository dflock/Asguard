# U2: Ask about compact storage for parses with extensions

**Type:** upstream conversation (no Asguard code) · **When:** Anytime; after S5

## Why

#617's compact storage is used only when `options.extensions.is_none()`. Asguard always parses with a registry, so it pays about 1.7× the memory (1,070 MiB versus 627 MiB for 14,000 pages).

## Steps

- Ask whether direct storage after an extension session finishes editing is planned, before drafting an issue.
- Include S5's render timing if the slowdown is real.
- Cite the measurements in `spike/RESULTS.md` §12.
