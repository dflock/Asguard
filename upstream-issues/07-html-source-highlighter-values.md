# html: any `source-highlighter` value turns highlighting on, including `none`

With the `highlighting` feature, acdc highlights source blocks with giallo
whenever `source-highlighter` is set, whatever its value: `giallo`, `rouge`,
`none`, an empty value or a typo all give the same output, with no warning. Only
an unset attribute turns it off. Asciidoctor only highlights for a highlighter it
knows, so `:source-highlighter: none` has the opposite effect in the two, and a
document that sets `giallo`, as the HTML converter README suggests, isn't
highlighted by Asciidoctor. This looks at least partly deliberate (the converter
only checks that the attribute is set, and
`fixture_expectations_follow_effective_header_highlighter` expects an empty value
to turn highlighting on), and it's useful for documents written for Rouge. But
the README doesn't say so, or that `:source-highlighter!:` is the way to turn it
off. Checked on `main` at `c09d018db`.

## Suggestion

1. Document the rule in the HTML converter README: any value turns on giallo
   highlighting, and unsetting the attribute turns it off.
2. Optionally, treat `none` as off, as Asciidoctor effectively does.

I'm happy to send a PR for either, if you tell me which behaviour you intend.
