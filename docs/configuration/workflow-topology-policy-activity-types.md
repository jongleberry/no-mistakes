# Workflow activity type policy

The [`workflow-topology-policy`](../rules/workflow-topology-policy.md)
option `forbiddenActivityTypes` bans explicit GitHub Actions trigger activity
types. This keeps activity types that create unwanted workflow runs out of the
repository's trigger declarations.

Each entry has a `types` list of exact, case-sensitive strings and an optional
`events` list of exact event names. Omitted `events` applies to every event;
`events: []` applies to none. Omitted `forbiddenActivityTypes`, an empty policy
list, or an entry with `types: []` bans nothing.

Scalar or sequence `on` declarations, event mappings without `types`, and
non-string `types` values or sequence members are ignored. The policy judges
explicit declarations; it does not expand default activity types or validate
which activity types GitHub accepts for an event. No automatic fix is applied.

CLI `check`, async Node `check({ root, config })`, and `analyzeProject()` check
reports read this same YAML option and return the same findings and suppressions.
