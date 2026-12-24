# `duplication`

## Why and when

Duplicated logic can drift as each copy changes. Enable this rule to find
copied blocks across JavaScript, TypeScript, Rust, Go, Java, Kotlin, C#, Swift,
Dart, Ruby, PHP, Elixir, and Bash that should share an implementation.

## What it catches

The rule compares parsed tokens within and across selected files of the same
language (JavaScript and TypeScript share one language family; unrelated
languages are never compared against each other). It uses prepared OXC tokens
for JavaScript and TypeScript, and one pinned tree-sitter parse per file for
Rust, Go, Java, Kotlin, C#, Swift, Dart, Ruby, PHP, Elixir, and Bash.

Bash treats a newline between parsed sibling commands like a semicolon.
A continued argument stays part of the same command.

Two spans in the same file must be disjoint. A repeated statement shifted
by one line within the same run is not a second copy. In Rust, out-of-line
module declarations (`pub mod orders;`) and imports or re-exports
(`pub use orders::Order;`) split the token stream. Inline modules still
contribute their bodies, so copied functions inside them remain detectable.

It ignores formatting and comments and tolerates consistent identifier renaming.
Member and field names after `.`, `?.`, `&.`,`->`, `?->`, `::`, or `..`, static
property and struct keys, JSX attribute and intrinsic element names, Bash
command names, and literal text distinguish otherwise similar blocks. Files
that fail to parse are reported as `unanalyzable` without aborting the rest of
the run. The similarity of a clone joined across unmatched lines is the ratio
of matched tokens to tokens in the longer joined span.

## Options and defaults

```yaml
version: 2
rules:
  - rule: duplication
    scope: repository
    options:
      minLines: 4
      minTokens: 20
      minSimilarity: 1
      maxGapLines: 0
```

The defaults are 5 matched lines per fragment, 25 matching tokens,
0.85 minimum similarity, and up to 2 unmatched lines between segments.
Each matching segment of a gap join must meet `minTokens` on its own.
Set `maxGapLines` to zero to disable joining across gaps. The first
matching `thresholds` entry supplies `minLines` or `minSimilarity` for
its `paths` globs. Both fragments must meet their configured thresholds.
The default and folder `minSimilarity` settings accept values from 0.5 to 1,
inclusive. The underlying detector can collapse candidates that start on the
same lines in both files, even when their token offsets differ.

Set `baselineFile` to a committed version 1 baseline JSON file. Use the
finding's `file` and `target` for the entry's `file` and `symbol`.
The `max` sets the greatest number of matched lines allowed in either
fragment. Inline `exceptions` take the same entries. `file` is a path and
never a glob. Both default to
empty. The target combines the partner path with both token fingerprints. Later
occurrences with the same fingerprints in that file pair add a source-order
ordinal to the target.

## Valid example

```ts
// src/payment.ts
export function validatePayment(order: Order) {
  const id = order.id;
  const amount = order.amount;
  if (!id || amount < 0) {
    throw new Error("Invalid payment");
  }
  return { id, amount };
}
```

## Counterexample

```ts
// src/payment.ts
export function validatePayment(order: Order) {
  const id = order.id;
  const amount = order.amount;
  if (!id || amount < 0) {
    throw new Error("Invalid payment");
  }
  return { id, amount };
}
```

```ts
// src/refund.ts
export function validateRefund(order: Order) {
  const id = order.id;
  const amount = order.amount;
  if (!id || amount < 0) {
    throw new Error("Invalid payment");
  }
  return { id, amount };
}
```

## Fix

Extract the shared validation and call it from both modules.

## Suppression

Use `no-mistakes-disable-file duplication` at the top of a source file,
`no-mistakes-disable-line duplication` on a line, or
`no-mistakes-disable-next-line duplication` directly before it, using that
language's comment syntax (`//` in JS/TS, Rust, Go, Java, Kotlin, C#, Swift,
Dart, and PHP; `#` in Ruby, PHP, Elixir, and Bash). Suppressed
lines split the token input before detection. With `check --include-suppressed`,
the report identifies the directive on either fragment when it hides an
otherwise reportable clone.

Rust also honors a directive in an ordinary block comment
(`/* no-mistakes-disable-file duplication */`, or a `*`-led multi-line block).
A Rust doc comment (`///`, `//!`, `/** */`, `/*! */`) and a string literal never
suppress; the doc form reports `invalid-disable-directive`. In a multi-line
block comment, a line whose text starts in the first column right after a `*`
leader with no space (`*no-mistakes-...`) is not read; put a space after `*`.
Ruby and Bash comments come from the tree-sitter comment nodes, so a `#` inside
a string or Bash heredoc is not a directive, and a Ruby `#` comment directly
after code is. A file that does not parse falls back to the lexical scan.

In Rust macros, `$crate` stays a fixed token: a body using `$crate::helper()` does
not match an identical body using `named::helper()`, while consistent renames of
ordinary metavariables (`$order` to `$ticket`) still match.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

[`complexity`](complexity.md) evaluates branching within a function.
[`crap`](crap.md) combines that complexity with line coverage.

The rule runs through CLI `check`, async Node `check()`, and
`analyzeProject()`.

## Stale exceptions

An `exceptions` or `baselineFile` entry is used when its file and clone fingerprint
name a duplicate, also when that duplicate is over the entry's `max`. A stale entry
is reported as `unused-allow-entry` after a complete scan. For `baselineFile` that
means every file in the application's `include`. For `exceptions`, a source file
outside `include` keeps the scan incomplete, so stale ones are reported only
without a narrowing `include`. A
partial or failed scan can miss the other half of a clone pair and leaves the
entry unaudited, unless one of its two files was deleted. A file that Git still
tracks, for example in a sparse checkout, is not deleted. A `baselineFile` entry
that names a file outside the rule's scope is left alone, so several rule
applications can share one file when their scopes do not overlap. Applications
that check the same files need separate baseline files: each one judges every
entry in its scope by its own options, and would report an entry that only the
other one uses. Remove a reported entry from the file it is in. Set
`reportUnusedAllowEntries: report` to fail the check on stale entries.
