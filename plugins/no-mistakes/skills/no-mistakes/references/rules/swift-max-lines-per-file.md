# `swift-max-lines-per-file`

Caps Swift source and test file length in **code lines**, not physical lines.

```yaml
rules:
  - rule: swift-max-lines-per-file
    scope: repository
    options:
      srcMax: 3
      testMax: 10
```

Counterexample: a 900-line Swift source file. Blank lines and comments are
ignored, while string, multiline string, extended raw string, and regex literal
contents still count as code lines unless a line is entirely blank.

## Why and when

Use this rule when Swift files need a reviewable size budget and tests should
not crowd production modules.

## What it catches/requires

Non-test `.swift` files must stay within `srcMax`; test files must stay within
`testMax`. The rule parses each selected Swift file with `tree-sitter-swift`,
ignoring blank lines, line comments (`//`, `///`), block comments (`/* */`,
`/** */`), nested block comments (`/* outer /* inner */ outer */`), and
comments inside string interpolations. Lines containing both code and comments
count once. Non-blank lines inside regular strings, multiline strings
(`"""..."""`), extended raw strings (`#"..."#`, `#"""..."""#`), and extended
regex literals (`#/.../#`) count as code lines even when they contain `//` or
`/* */`.

The rule anchors the file-wide finding at line 1.

## Options and defaults

- `srcMax` — maximum code lines for non-test `.swift` files (defaults to `200`).
- `testMax` — maximum code lines for test `.swift` files (defaults to `500`).
- `roots` — directories to scan; defaults to the rule application's target roots.
- `excludes` — path globs or literal path substrings to skip (defaults to empty).
- `allow` — path globs to suppress with unused-entry auditing (defaults to empty).
- `testRoots` — globs classifying test files (defaults to `["**/Tests/**", "**/tests/**", "**/*Tests/**"]`). Setting `testRoots` replaces the defaults.

## Valid example

```swift
struct OrderSummary {
    let total: Int
}
```

## Counterexample

One source file exceeds `srcMax`.

```swift
struct OrderService {
    let taxRate = 0.08
    let discount = 0.1
    let handlingFee = 2.0
}
```

## Fix

Split cohesive types and extensions into smaller Swift files, move inline
fixtures into saved fixture files, or configure `testRoots`, `excludes`, or
`allow` for generated or intentionally large files.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an
analysis warning (requested effort low; effective effort max because this rule
has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

Selected `.swift` files that cannot be read as valid UTF-8 or fail Swift syntax
parsing (including unclosed nested block comments that `tree-sitter-swift`
falls back to parsing as `custom_operator` tokens containing `/*`, `*/`, or
`//`) produce an `unanalyzable` diagnostic instead of silently passing. For a
file that compiles, see [Swift files that cannot be parsed](../limits-and-fallbacks.md#swift-files-that-cannot-be-parsed).

The shared `options.unanalyzable` setting inherits the repository policy:
`report` (the default) fails, `advise` emits non-failing advice, and `ignore`
omits uncertainty. Definite violations remain failures under every policy,
including when `effort: low` falls back to `max`.

Configured scope, includes, excludes, `allow`, and suppressions apply to both
channels, including directives retained in an invalid UTF-8 read error; source
bytes are never reinterpreted as analyzable code.

## Suppression

Use `allow` for an intentional path exception (audited by
`unused-allow-entry`), or add a leading
`// no-mistakes-disable-file swift-max-lines-per-file` comment for a file
exception. Because the finding is anchored at line 1,
`no-mistakes-disable-next-line` on line 1 does not suppress it; use
`no-mistakes-disable-file` or `no-mistakes-disable-line` on line 1.
`check --include-suppressed --format json` shows suppression records.

An `allow` glob that matches only successfully checked files and suppresses no
raw finding produces an `unused-allow-entry` advisory by default. Repository
`reportUnusedAllowEntries: report` makes these diagnostics fail; `ignore` omits
them. See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

## Related rules

[`swift-no-raw-print`](swift-no-raw-print.md),
[`swift-no-unguarded-darwin-import`](swift-no-unguarded-darwin-import.md),
[`swift-viewmodel-main-actor`](swift-viewmodel-main-actor.md),
[`rust-max-lines-per-file`](rust-max-lines-per-file.md), and
[`csharp-max-lines-per-file`](csharp-max-lines-per-file.md).
