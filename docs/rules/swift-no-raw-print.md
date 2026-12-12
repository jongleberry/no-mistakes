# `swift-no-raw-print`

Flags raw `print(` and `Swift.print(` calls in executable `.swift` code. Method calls such
as `logger.print(` are ignored.

Why: raw `print` bypasses the process logger, so debug noise and secrets cannot
be filtered or attributed in production logs.

Counterexample: `print("[DEBUG]", message())` or `Swift.print("loaded")`.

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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/swift-no-raw-print.md).
