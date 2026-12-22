# `no-mistakes swift`

Query the Swift package graph: which files import a Swift file, and which test
targets cover it. Built on the Swift facts already integrated into the dependency
graph (`swift-import`, `swift-ref`, `swift-package` edges).

Configure analyzed SwiftPM packages via `tests.swift.packages` and Xcode
projects/workspaces via `tests.swift.xcode`; no Swift analysis happens without
at least one configured entry.

```yaml
tests:
  swift:
    packages:
      - swift-clients/core
      - swift-clients/ui
    xcode:
      workspaces:
        - path: ios/App.xcworkspace
          scheme: App
```

## Subcommands

| Command                                       | Purpose                                                              |
| --------------------------------------------- | -------------------------------------------------------------------- |
| [`swift importers`](swift-importers.md)       | Swift files that import or reference a Swift file.                   |
| [`swift test-targets`](swift-test-targets.md) | SwiftPM and Xcode test targets that transitively cover a Swift file. |

Shared options: `--root`, `--config`, `--format` (default `human`), and `--json`.

See [`Graph edges`](../graph-edges.md) for the Swift edge kinds these queries use.
