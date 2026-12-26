# `no-mistakes swift importers`

List the Swift source files that import or reference a given Swift file, following
`swift-import` and `swift-ref` edges (direct and transitive).

```sh
no-mistakes swift importers swift-clients/core/Sources/CoreAPI/Endpoint.swift --json
```

JSON output returns `{ importers, warnings }`. Each importer row has `file` and
traversal `depth` (1 = direct); `warnings` surfaces any non-fatal
`swift-xcode-incomplete` diagnostics from configured Xcode inputs, and
`swift-manifest-incomplete` for each `Package.swift` line whose targets, dependencies or local packages could
not be read. Without a line, the warning names an unreadable manifest or a configured
folder with no usable manifest. Requires `tests.swift.packages` or `tests.swift.xcode` in config.

Node API: `swiftImporters(options)`.

The queried Swift file must exist or be known to Git as deleted. A mistyped
path returns `not a file`; an existing file with no importers returns an empty
`importers` array.
