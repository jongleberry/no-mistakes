# `swift-no-unguarded-darwin-import`

<!-- cspell:ignore getpagesize macCatalyst srcs -->

## Why and when

Enable this rule on portable SwiftPM test targets that also compile on Linux. An
unconditional import of an Apple-only module prevents the test target from
compiling where the module is unavailable.
[Swift conditional compilation](https://docs.swift.org/latest/documentation/the-swift-programming-language/statements/#Conditional-Compilation-Block).

## What it catches

The rule inspects `.swift` files that belong to declared `.testTarget(...)`
entries in a portable `Package.swift`. It skips:

- Non-test SwiftPM targets (`.target`, `.executableTarget`, `.macro`, `.plugin`,
  and `.systemLibrary`), such as a macOS app's `Sources/` entry point.
- Xcode and XcodeGen app projects that have no `Package.swift`.

A `platforms:` list only sets deployment floors, so it never exempts a package.
With no explicit test target path, the rule looks in the first existing directory
among `Tests`, `Sources`, `Source`, `src`, and `srcs`. For a single test target
and Swift tools version 5.9 or later, the directory itself can hold the target
when the named subdirectory is absent.

When an enclosing `Package.swift` is unreadable or its `platforms:` or
`targets:` cannot be determined statically (for example, conditional compilation
in the manifest, multiple top-level package initializers, escaped target paths,
version-specific `Package@swift-*.swift` manifests without a matching
`tests.swift.toolchainVersion`,
or uses of `package.targets` that may expose mutable target objects), matching imports are routed through
`options.unanalyzable`. When `tests.swift.toolchainVersion` is set, the rule
selects and parses the manifest SwiftPM would load for that toolchain.

Inside portable SwiftPM test targets, the rule reports plain and selective
imports of configured modules. It points to the `import` keyword when the
declaration spans lines, follows a semicolon, or has attributes with arguments.
Comments and import-shaped text in strings and regex literals are ignored.

A `canImport(Module)` guard proves an import of that same module. An `os(...)`
guard proves the branch excludes Linux when it names a recognized Apple or
non-Linux platform (`macOS`, `iOS`, `tvOS`, `watchOS`, `visionOS`, `Windows`,
`FreeBSD`, and similar). Both `!os(Linux)` and `!(os(Linux))` prove the branch
excludes Linux. Conjunctions (`&&`) combining a proven guard with
other predicates—such as `#if os(iOS) && !targetEnvironment(macCatalyst)` or
`#if os(macOS) && canImport(AppKit)`—and disjunctions (`||`) where every branch
proves the guard—such as `#if (os(iOS) || os(macOS)) && !targetEnvironment(macCatalyst)`—are
decidable. These proofs apply to the selected `#if` or `#elseif` branch and its
nested blocks. Each sibling branch needs its own proof. A branch without a
provable guard is unanalyzable. This includes bare feature flags (`#if DEBUG`),
negated guards (`#if !os(macOS)`), disjunctions with an unproven branch
(`#if canImport(Darwin) || DEBUG`), and `#else` without a proven enclosing
guard.

## Valid example

```swift
// Package.swift
// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Clock",
    targets: [
        .testTarget(name: "ClockTests"),
    ]
)
```

```swift
// Tests/ClockTests/ClockTests.swift
import XCTest
#if canImport(Darwin)
import Darwin

final class ClockTests: XCTestCase {
    func testPageSizeIsPositive() {
        XCTAssertGreaterThan(Darwin.getpagesize(), 0)
    }
}
#endif
```

## Counterexample

```swift
// Package.swift
// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Clock",
    targets: [
        .testTarget(name: "ClockTests"),
    ]
)
```

```swift
// Tests/ClockTests/ClockTests.swift
import XCTest
import Darwin

final class ClockTests: XCTestCase {
    func testPageSizeIsPositive() {
        XCTAssertGreaterThan(Darwin.getpagesize(), 0)
    }
}
```

## Related rules

- [`swift-viewmodel-main-actor`](swift-viewmodel-main-actor.md) checks actor
  isolation on Swift view models.
- [`swift-no-raw-print`](swift-no-raw-print.md) checks raw Swift print calls.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/swift-no-unguarded-darwin-import.md).
