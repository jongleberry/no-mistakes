# `swift-viewmodel-main-actor`

Requires Swift `class` types whose names end with `ViewModel` to be annotated
`@MainActor` (including `@MainActor(unsafe)`). `struct`, `actor`, and
`extension` declarations are ignored. Scope files with rule `include` /
`exclude`.

The rule ignores class-shaped text in comments, ordinary/raw/multiline strings,
and extended regex literals. Suppression directives are read from the original
source.

Why: a ViewModel class without `@MainActor` can mutate UI state off the main
actor.

Counterexample: `@Observable final class BrokenViewModel { var value = 0 }`.

Options:

- `suffix` — type-name suffix (default `ViewModel`)
- `attribute` — required attribute name (default `MainActor`)
- `allow` — path globs to skip
- `message` — extra hint appended to the finding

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

An `allow` glob that matches only successfully checked files and suppresses no
raw finding produces an `unused-allow-entry` advisory by default. Remove the stale entry.
Overlapping entries are all considered used when they match a raw finding,
even when an inline suppression also applies. Partial or uncertain scopes do
not produce stale-entry advisories.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/swift-viewmodel-main-actor.md).
