# `package-json-nested-workspace-coverage`

## Why and when

Use this rule when nested workspace configuration must exactly represent the
packages a selected workspace depends on.

## What it requires

It reports missing, extra, or mis-scoped nested workspace entries relative to
the configured dependency package inventory. Entries are read from a
`workspaces` array or from the object form, `"workspaces": { "packages": [...] }`.

## Options and defaults

`roots` selects package manifests, `dependencyNamePrefixes` limits dependency
names, and `dependencyFields` selects manifest fields. `dependencyFields`
defaults to `dependencies`, `devDependencies`, and `optionalDependencies`;
the other lists default to empty.

The shared `include` and `exclude` filters, on the rule entry or on its project,
decide which roots are reported. Match the root's own `package.json`, such as
`apps/admin/package.json` or `apps/admin/**`. A manifest that they leave out is
still read, so its dependencies still count for the reported roots. For one that
cannot be read or parsed, see [Unanalyzable inputs](#unanalyzable-inputs).
Each entry reports only roots of its own `projects`. Name the projects of the
dependency packages there too: when no entry of this rule selects their project,
the rule reports that the dependency has no visible `package.json`.

```yaml
rules:
  - rule: package-json-nested-workspace-coverage
    scope: repository
    options:
      roots: [apps]
      dependencyNamePrefixes: ['@shared/']
```

`roots` accepts literal directories and directory globs. Each matching tracked
`package.json` is a separate root.

`no-mistakes-config` validates every `roots` entry against the tracked
repository inventory, so a deleted directory or a glob that matches nothing
fails before it can silently disable nested-workspace coverage.

The following block is an extended reference of glob roots and field
selection. The Options example above is the one Valid and Counterexample
execute.

```yaml
rules:
  - rule: package-json-nested-workspace-coverage
    scope: repository
    options:
      roots: [apps, lambdas/*]
      dependencyNamePrefixes: ['@shared/']
      dependencyFields: [dependencies, devDependencies, optionalDependencies]
```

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
top-level workspace membership; `workspace-package-cycles`
checks the resulting package graph.

Requires each configured package root to list exactly the explicit workspace
directories for matching dependencies declared by that root and its descendant
package manifests.

## Fix

Add the exact POSIX-relative package directory to the root's `workspaces`
array or `workspaces.packages`, remove a stale matching entry, replace a
wildcard with explicit paths, or make the dependency target visible. For a
manifest that cannot be parsed, fix the file: `package.json` allows no comments
or trailing commas. Leave out a template that is right as it is; see
[Suppression](#suppression).

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

A `package.json` of a reported root, or below one, that cannot be read or parsed is an ordinary finding on that file, because its workspaces and dependencies are unknown. It is reported even when `include` names only the root. `exclude`, on the entry or its project, `projects` and `filesystem.skipDirectories` leave it out; the dependencies it declares are then unknown, so an entry that only it needs is reported as unused. One outside every configured root is not reported by this rule. `options.unanalyzable` has no effect.

## Suppression

Directives are read as text, so a `//` directive in the file can still hide a
finding even though `package.json` allows no comments. For an intentional
exception in `workspaces`, leave out the root with `exclude`, or narrow
`roots`, `dependencyNamePrefixes`, or `dependencyFields`.

Leave out a template that is not JSON yet with the rule entry's `exclude`, which
stands beside `options`:

```yaml
rules:
  - rule: package-json-nested-workspace-coverage
    scope: repository
    exclude: ["apps/templates/**"]
    options:
      roots: [apps]
      dependencyNamePrefixes: ['@shared/']
```

## Invalid UTF-8

The `workspaces` line number is taken from a lossy decode, so a stray byte does not hide that line. Package manifests are still parsed as strict JSON, so an invalid UTF-8 `package.json` in or below a reported root is reported as one that cannot be parsed. `include`, `exclude` and `projects` can leave a root out.
