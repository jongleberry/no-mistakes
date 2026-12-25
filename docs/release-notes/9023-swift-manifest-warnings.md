---
section: checks
---

### Unread Swift manifests are reported by graph queries and test plans

- `dependents`, `dependencies`, `related` and their Node API functions now say
  when a Swift package manifest or an Xcode project could not be read completely.
  `diagnostics` has a `swift-manifest-incomplete` entry with the file and line, or
  a `swift-xcode-incomplete` entry. The CLI also prints it on stderr. Before, the
  answer could be empty without a reason. Exit codes do not change.
- `tests plan swift` now gives the same result for a changed `Package.swift` with
  `.target(name: "Core" + edition)` and with `.target(name: edition + "Core")`.
  Both give the `swift-manifest-unsupported-dynamic` warning and keep the tests of
  the package and of the packages that depend on it. Before, the first form gave no
  warning, and the second form did not select those tests as dependents. The plain
  name `"Core\(edition)"` and computed package names, paths, URLs and versions
  follow the same rule. For all of these forms, a matching `fullSuiteTriggers`
  pattern or the global fallback now runs the full suite. The
  [saved example](../../fixtures/test-plan/swift-computed-name) holds three forms.
- A comment in a `dependencies` or `plugins` list of a target no longer causes the
  `swift-manifest-unsupported-dynamic` warning.
