# `rust-max-lines-per-file`

Caps Rust source and test file length in **code lines**, not physical lines.

Counterexample: a 900-line Rust source file. Blank lines and comments are ignored, but Rust string and raw-string literal contents still count as code lines because they are part of the file body.

## Why and when

Use this rule when Rust files need a reviewable size budget and tests should
not crowd production modules.

## What it catches/requires

Non-test Rust files must stay within `srcMax`; test files must stay within
`testMax`. Blank lines, a leading `#!` shebang line, and comment-only lines
(including documentation and nested block comments) are ignored; a leading UTF-8
byte order mark is stripped before counting, while `#![...]` inner attributes
still count. Whitespace between comments on the same line is ignored too. A line containing both code and comments counts once.
String and raw-string literal body lines containing text count even when they
contain comment markers; entirely blank lines are skipped, including inside literals.

A test file has basename `tests.rs` or a repository-relative path containing a
`tests/` directory. Names such as `options_tests.rs` outside that directory use
`srcMax`; the rule does not inspect `#[cfg(test)]` to classify files.

The repository's contributor guideline is stricter: 200 physical lines for
source and 500 for tests. Audit tracked files with the command below and split cohesive modules when they
exceed that guideline:

```sh
git ls-files -z '*.rs' | xargs -0 wc -l
```

## Valid example

```rust
pub fn parse(input: &str) -> Result<(), Error> { todo!() }
```

## Counterexample

One source file contains unrelated parsing, HTTP, storage, and hundreds of
inline fixture lines beyond `srcMax`.

```rust
pub fn too_long() {
    let a = 1;
    let b = 2;
    let c = 3;
    let d = 4;
}
```

## Related rules

[`rust-no-inline-tests`](rust-no-inline-tests.md) moves tests out of production
files; [`rust-no-inline-allows`](rust-no-inline-allows.md) keeps lint policy
visible.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/rust-max-lines-per-file.md).
