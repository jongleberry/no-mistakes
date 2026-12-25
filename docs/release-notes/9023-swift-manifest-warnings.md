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
  warning, and the second form did not select those tests as dependents. Computed
  package names, paths, URLs and versions follow the same rule. With the global
  fallback enabled, the first form now runs the full suite, as the second already
  did. The [saved example](../../fixtures/test-plan/swift-computed-name) holds both
  orders.
