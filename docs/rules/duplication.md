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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/duplication.md).

## Stale exceptions

An `exceptions` or `baselineFile` entry is used when its file and clone
fingerprint name a duplicate. A duplicate that outgrew the entry's line ceiling
is reported on its own, and the entry still counts as used. A stale entry is
reported as `unused-allow-entry`, because it would hide the same clone if it came
back. A partial or failed scan can miss the other half of a clone pair and leaves
the entry unaudited, unless one of its two files was deleted.
