# `swift-max-lines-per-file`

Caps Swift source and test file length in **code lines**, not physical lines.

Counterexample: a 900-line Swift source file. Blank lines and comments (including
doc comments and nested block comments) are ignored, while string, multiline
string, extended raw string, and regex literal contents still count as code
lines unless a line is entirely blank.

## Why and when

Use this rule when Swift files need a reviewable size budget and tests should
not crowd production modules.

## What it catches/requires

Non-test Swift files must stay within `srcMax`; test files must stay within
`testMax`. Comments are classified through `tree-sitter-swift`, so line
comments (`//`, `///`), block comments (`/* */`, `/** */`), and nested block
comments (`/* outer /* inner */ outer */`) are ignored while comment markers
inside strings, multiline strings (`"""..."""`), extended raw strings
(`#"..."#`), and extended regex literals (`#/.../#`) remain code lines.
Comments inside string interpolations (`\( /* note */ value )`) are ignored.
A line containing both code and comments counts once.

By default, files matching `**/Tests/**`, `**/tests/**`, or `**/*Tests/**` use
`testMax`; all other selected `.swift` files use `srcMax`. Custom `testRoots`
replace those defaults.

Swift files that cannot be read as UTF-8 or contain syntax errors (including
unclosed nested block comments that `tree-sitter-swift` falls back to parsing
as `custom_operator` tokens containing `/*`, `*/`, or `//`) are reported as
`unanalyzable` instead of silently skipped. A file that compiles can also be
reported, because the parser does not know every Swift form.

## Valid example

```swift
struct OrderSummary {
    let total: Int
}
```

## Counterexample

One source file bundles unrelated parsing, billing, and storage logic beyond
`srcMax`.

```swift
struct OrderService {
    let taxRate = 0.08
    let discount = 0.1
    let handlingFee = 2.0
}
```

## Related rules

[`swift-no-raw-print`](swift-no-raw-print.md) guards logging boundaries;
[`swift-viewmodel-main-actor`](swift-viewmodel-main-actor.md) guards UI actor
isolation; [`rust-max-lines-per-file`](rust-max-lines-per-file.md) and
[`csharp-max-lines-per-file`](csharp-max-lines-per-file.md) provide the Rust
and C# analogues.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/swift-max-lines-per-file.md).
