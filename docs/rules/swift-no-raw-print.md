# `swift-no-raw-print`

Flags raw `print(` and `Swift.print(` calls in executable `.swift` code. Method calls such
as `logger.print(` are ignored. Scope files with rule `include` / `exclude`;
skip a logger fallback with `allow`.

Why: raw `print` bypasses the process logger, so debug noise and secrets cannot
be filtered or attributed in production logs.

Counterexample: `print("[DEBUG]", message())` or `Swift.print("loaded")`.

Options:

- `allow` — path globs to skip
- `message` — extra hint appended to the finding

## Why and when

Use this rule in Swift applications and libraries where production logging must
be filterable, attributable, and safe for sensitive values.

## What it catches/requires

Raw `print(` and `Swift.print(` calls in selected `.swift` files are findings;
receiver-qualified calls such as `logger.print(` are allowed.

## Valid example

```swift
logger.info("loaded profile")
```

## Counterexample

```swift
print("loaded profile")
```

## Related rules

[`swift-viewmodel-main-actor`](swift-viewmodel-main-actor.md) protects UI
concurrency; this rule protects logging boundaries.

An `allow` glob that matches only successfully checked files and suppresses no
raw finding produces an `unused-allow-entry` advisory by default. Remove the stale entry.
Overlapping entries are all considered used when they match a raw finding,
even when an inline suppression also applies. Partial or uncertain scopes do
not produce stale-entry advisories.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/swift-no-raw-print.md).
