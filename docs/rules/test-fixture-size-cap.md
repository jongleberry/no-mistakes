# `test-fixture-size-cap`

Caps literal fixture cardinalities in configured test and helper files. A
generated row list past the configured threshold is reported. Record tables,
dynamic lengths, and files outside the configured scopes stay silent. The each
form stays off until `eachCalls` names a callee.

## Why and when

Enable this rule when tests or shared fixture helpers build literal arrays
large enough to dominate runtime or memory. The threshold and the file globs
are configuration, so the check follows the repository's own test layout.

## What it catches

In files matching `scopes.tests` or `scopes.helpers`, the rule reports each
literal cardinality strictly greater than `threshold`:

- `Array.from({ length: N }, ...)` when the object initializer's last `length`
  data property is a numeric literal. An identifier key, a string key `"length"`,
  and a computed string `"length"` all count. A later `length` data property
  overrides an earlier one. A later getter or setter named `length`, a spread,
  or a computed key that is not a known non-`length` literal clears that
  length, so the call stays silent. A computed string or number that is not
  `length` leaves the earlier literal in place.
- `new Array(N)` and a call `Array(N)` when there is exactly one argument and
  that argument is a numeric literal. Both use the `new Array length` message.
  `new Array(1, 2, 3)` and `Array(1, 2, 3)` are element lists, not lengths.
  The callee must be the identifier `Array`. `window.Array` is not matched,
  and the rule does not resolve bindings.
- Calls named by `eachCalls` when the first argument is a literal array.
  `eachTableMode` controls which table elements count and where findings appear.

`1_001` and `0x400` use their integer values. `1_024` and `0x400` are the same
cardinality. A value equal to `threshold` is allowed. An entry in `exemptions`
is allowed even when it is over the threshold.

These forms are silent: a non-literal length (`rows.length`, `count`), a
negative or fractional number, a non-finite number, optional chaining,
a parenthesized callee, a parse error, and a non-JavaScript file. Production
files that match neither scope are not scanned.

## Valid example

```ts
// widgets.test.ts
const boundary = Array.from({ length: 1_000 }, () => ({ name: "widget" }));
const width = Array.from({ length: 1_024 }, () => ({ name: "widget" }));
const listed = new Array(1, 2, 3);
it.each([{ port: 5432 }])("record %j", () => {});
it.each([12, 1_600])("mixed size %i", () => {});
it.each([[48], [1_800]])("mixed row %i", () => {});
it.each([[86_400, "daily"], [7_200, "every 2h"]])("interval %i", () => {});
// src/orders.ts
export const rows = Array.from({ length: 5_000 }, () => ({ name: "order" }));
```

## Counterexample

```ts
// widgets.test.ts
const rows = Array.from({ length: 1_001 }, () => ({ name: "widget" }));
const wide = Array(10_000);
// The table produces one finding with all-elements.
it.each([[1_200], [1_400]])("scale %i", () => {});
```

## Related rules

[`test-no-dependency-pins`](test-no-dependency-pins.md) rejects exact version
assertions in tests. [`rust-max-lines-per-file`](rust-max-lines-per-file.md)
caps Rust source length. This rule does not cap file bytes.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-fixture-size-cap.md).

## Stale exceptions

An `exemptions` entry is used when the literal size would otherwise produce a
finding. In `all-elements` mode, the table must consist entirely of oversized
sizes before exemptions apply. The rule reports `unused-allow-entry` after all
relevant files in scope are checked successfully.
