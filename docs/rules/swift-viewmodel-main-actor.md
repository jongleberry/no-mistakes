# `swift-viewmodel-main-actor`

Requires Swift `class` types whose names end with `ViewModel` to be annotated
`@MainActor` (including `@MainActor(unsafe)`). `struct`, `actor`, and
`extension` declarations are ignored.

The rule ignores class-shaped text in comments, ordinary/raw/multiline strings,
and extended regex literals. Suppression directives are read from the original
source.

Why: a ViewModel class without `@MainActor` can mutate UI state off the main
actor.

Counterexample: `@Observable final class BrokenViewModel { var value = 0 }`.

## Why and when

Use this rule for Swift UI code where ViewModels can be called from arbitrary
tasks and must serialize UI-state mutation on the main actor.

## What it catches/requires

Class declarations whose names end in the configured suffix must carry the
configured actor attribute. Structs, actors, and extensions are ignored.

## Valid example

```swift
@MainActor
final class ProfileViewModel {}
```

## Counterexample

```swift
final class ProfileViewModel {}
```

## Related rules

[`swift-no-raw-print`](swift-no-raw-print.md) covers Swift runtime hygiene;
Swift test planning and package boundaries are documented in the configuration
guide.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/swift-viewmodel-main-actor.md).
