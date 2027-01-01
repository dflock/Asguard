# parser: tell whether each warning is recovered content

**Type:** feature request · **Crate:** `acdc-parser` · **Repository:** nlopes/acdc

Checked at `a380ab974`. `ParseResult::source_recovery()` (`parsed.rs:503`) returns the first warning whose kind means the parser recovered source content or structure. The kinds are chosen in `ParseResult::from_cell` (`parsed.rs:402`):

```rust
WarningKind::ConditionalError { .. }
    | WarningKind::ContentRecovery { .. }
    | WarningKind::IncludeSource { .. }
    | WarningKind::UnsupportedCounter { .. }
    | WarningKind::UnterminatedDelimitedBlock { .. }
    | WarningKind::UnterminatedTable { .. }
    | WarningKind::TableUnknownFormat { .. }
    | WarningKind::TableIncompleteRow
    | WarningKind::TableCellOverflow { .. }
    | WarningKind::TableColumnCount { .. }
```

A site generator with a strict mode wants to make every recovery an error, not only the first, and leave presentation warnings such as `section-level-out-of-sequence` as warnings. The first recovery is enough to fail a build, but not to report every place that needs fixing.

Today the application has to copy that list. Asguard keeps its own list of codes, which will drift when acdc adds a kind, and `WarningKind` is `#[non_exhaustive]`, so the compiler won't point that out.

Could acdc expose the classification per warning? Any one of these would do:

- `Warning::is_source_recovery(&self) -> bool`, or the same on `WarningKind`;
- `ParseResult::source_recoveries(&self) -> impl Iterator<Item = &Warning>`, next to `source_recovery()`.

`from_cell` could then use the same method, so the list lives in one place.
