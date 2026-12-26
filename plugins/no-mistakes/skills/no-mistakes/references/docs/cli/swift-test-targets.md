# `no-mistakes swift test-targets`

List the SwiftPM and configured Xcode test targets that transitively cover a
given Swift source file, following `swift-import`, `swift-ref`, and
`swift-package` edges to files that belong to a test target.

```sh
no-mistakes swift test-targets swift-clients/core/Sources/CoreAPI/Endpoint.swift --json
```

JSON output returns `{ testTargets, warnings }`. Each row in `testTargets` has
`target`, `package`, and `command`, and `warnings` surfaces any non-fatal
`swift-xcode-incomplete` diagnostics from configured Xcode inputs, and
`swift-manifest-incomplete` for each `Package.swift` line whose targets, dependencies or local packages could
not be read. Without a line, the warning names an unreadable manifest or a configured
folder with no usable manifest.

- **SwiftPM (`tests.swift.packages`)** — `package` is the package directory
  relative to the repo root, and `command` is `swift test --package-path
  <package> --filter <target>` (or the package's `tests.swift.baseCommands`
  argv in place of `swift test`).
- **Xcode (`tests.swift.xcode`)** — `package` is the `.xcodeproj` or
  `.xcworkspace` path relative to the repo root, and `command` is `xcodebuild
  test -project|-workspace <container> [-scheme <scheme>] [-testPlan <plan>]
  -only-testing:<target>` (or the container's `tests.swift.baseCommands` argv
  in place of `xcodebuild test`).

Requires `tests.swift.packages` or `tests.swift.xcode` in config.

Node API: `swiftTestTargets(options)`.

The queried Swift file must exist or be known to Git as deleted. A mistyped
path returns `not a file`; an existing file outside configured test targets
returns an empty `testTargets` array.
