# `package-json-nested-workspace-coverage`

## Why and when

Use this rule when nested workspace configuration must exactly represent the
packages a selected workspace depends on.

## What it requires

It reports missing, extra, or mis-scoped nested workspace entries relative to
the configured dependency package inventory.

A `package.json` at or below a configured root that cannot be parsed is
reported on that file: its workspaces and dependencies are unknown, so the
coverage it decides cannot be judged. The finding exists because a broken
manifest would otherwise pass silently — neither its own entries nor the
dependencies it declares are checked. Fix the file (JSON allows no comments or
trailing commas), or exclude a template that is not JSON yet with the rule
entry's `exclude`. A manifest outside every configured root is not reported.

## Valid example

A selected package whose nested workspace entries exactly cover its configured
workspace dependencies passes.

```json
// apps/package.json
{ "name": "app", "private": true, "workspaces": ["../packages/utils"] }

// apps/api/package.json
{ "name": "api", "dependencies": { "@shared/utils": "workspace:*" } }

// packages/utils/package.json
{ "name": "@shared/utils", "version": "1.0.0" }
```

## Counterexample

`apps/api/package.json` declares `@shared/utils`, but `apps/package.json` omits
`../packages/utils` from `workspaces`. A wildcard such as `../packages/*` that
covers a matching dependency package is also rejected: list the directory
explicitly. If a matching dependency has no unique visible `package.json`
target, the rule fails closed.

```json
// apps/package.json
{ "name": "app", "private": true, "workspaces": [] }

// apps/api/package.json
{ "name": "api", "dependencies": { "@shared/utils": "workspace:*" } }

// packages/utils/package.json
{ "name": "@shared/utils", "version": "1.0.0" }
```

## Related rules

[`package-json-workspace-coverage`](package-json-workspace-coverage.md) checks
top-level workspace membership; [`workspace-package-cycles`](workspace-package-cycles.md)
checks the resulting package graph.

Requires each configured package root to list exactly the explicit workspace
directories for matching dependencies declared by that root and its descendant
package manifests.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/package-json-nested-workspace-coverage.md).
