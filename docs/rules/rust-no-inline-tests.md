# `rust-no-inline-tests`

Flags inline items in non-test Rust files gated by a single bare `test` predicate.

Counterexample: tests embedded at the bottom of `src/lib.rs`.

## Why and when

Use this rule in shared Rust libraries where production modules should remain
small and integration fixtures should be visible to reviewers.

## What it catches/requires

The rule flags inline modules, functions, `use` items, and impl items with a
single bare `test` predicate. Both `#[cfg(test)]` and `#[cfg(test,)]` match.
Out-of-line module declarations such as `#[cfg(test)] mod tests;` and compound
predicates such as `#[cfg(all(test))]` are accepted. Sibling test modules and
integration tests are the supported locations.

## Valid example

```rust
// src/lib.rs
pub fn add(a: i32, b: i32) -> i32 { a + b }

#[cfg(test)]
mod tests;
```

## Counterexample

```rust
#[cfg(test)]
mod tests { #[test] fn adds() {} }
```

## Related rules

[`rust-max-lines-per-file`](rust-max-lines-per-file.md) enforces the resulting
file budgets; [`rust-no-inline-allows`](rust-no-inline-allows.md) keeps test
lint exceptions explicit.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/rust-no-inline-tests.md).
