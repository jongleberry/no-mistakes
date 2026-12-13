<!-- cspell:ignore usize -->

# `rust-no-inline-allows`

## Why and when

Use this rule when lint exceptions must be reviewed centrally instead of being
hidden beside the code they silence.

## What it catches/requires

Rust `#[allow(...)]` attributes in analyzed source are findings, including
function-, module-, and item-level attributes. An allowance inside
`#[cfg_attr(...)]` is reported at the enclosing attribute's first line,
including when conditional attributes are nested.

Documented `#[expect(..., reason = "...")]` and file-level
`#![expect(..., reason = "...")]` attributes are accepted. Rust checks that each
expectation still suppresses a real lint, so obsolete exceptions fail validation.
The workspace Cargo lint table holds shared policy; explicit clock-owner
expectations refer to the InvocationObserver boundary.

## Valid example

```rust
pub fn used_api() -> usize { 1 }
```

## Counterexample

```rust
#[cfg_attr(unix, allow(dead_code))]
fn unfinished_api() {}
```

## Related rules

[`rust-max-lines-per-file`](rust-max-lines-per-file.md) controls module size;
[`rust-no-inline-tests`](rust-no-inline-tests.md) controls test placement.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/rust-no-inline-allows.md)
