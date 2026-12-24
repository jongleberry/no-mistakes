# `forbidden-workspace-closure`

Reports when a configured workspace package can reach a forbidden dependency
through its package.json or configured Cargo dependency closure.

```yaml
rules:
  - rule: forbidden-workspace-closure
    scope: repository
    options:
      packages: ["@acme/app"]
      forbidden: ["@acme/secret"]
      dependencyTypes: [dependencies]
```

## Why and when

Use this rule when package manifests must prevent a selected workspace package
from bringing a prohibited package into its install/runtime closure.

## What it catches

It follows configured manifest dependency types, workspace aliases, and the
lockfile when configured, then reports a path to each forbidden package.
A plain version range such as `^1.0.0`, `~1.2.0`, `>=1.0.0 <2.0.0`,
`^0.9.0 || ^1.0.0` or `1.x` is a workspace edge when the version of the
workspace package satisfies it, because npm and Yarn then link that package.
This holds even when pnpm `linkWorkspacePackages` is off, which the rule does
not read. A range that the version does not satisfy installs the registry copy
and is not followed.
`catalog:` and `catalog:<name>` follow the pnpm catalog when that entry is
`workspace:*`, `workspace:~`, `workspace:^`, or a relative `workspace:`,
`file:`, or `link:` path. The catalog is read from the root
`pnpm-workspace.yaml` and from a local `include` that owns `catalog` or
`catalogs`. A relative catalog path is resolved from the file that defines
it. `catalog` and `catalogs.default` are the same default catalog. A setting
claimed by both the root file and a local include is not walked.
pnpm lockfile edges come from the project document. The env document's `.`
importer, used for config and package-manager dependencies, is not a workspace root.
A lockfile that cannot be parsed, or whose leading document is not an env
lockfile, is reported instead of "no pnpm importers".

## Options and defaults

`packages` and `forbidden` are the selected origins and blocked package names.
`dependencyTypes` defaults to `dependencies` and `optionalDependencies`.
`devDependencies` and `peerDependencies` count only when listed. Optional
`lockfile` adds resolved lockfile edges from `pnpm-lock.yaml`,
`package-lock.json` / `npm-shrinkwrap.json` (v2/v3), `yarn.lock` (Berry), or
text `bun.lock`. The closure follows only the lockfile's workspace importers:
a forbidden package that a registry package pulls in is not reported.
Optional `lockfileFormat` (`pnpm`, `npm`, `yarn`, or `bun`)
overrides basename detection and cannot be combined with `cargo` or used
without `lockfile`. npm v1, Yarn Classic v1, binary `bun.lockb`, malformed
files, and missing importers are reported on the `lockfile` option instead of
silently skipped.

Malformed `forbidden` globs fail configuration loading. The diagnostic
identifies the invalid list item and its source location, and `check` exits
with code 2.

## Valid example

The compliant manifest pair below passes because the `@acme/app` closure never
reaches `@acme/secret`.

```json
// packages/app/package.json
{ "name": "@acme/app", "version": "1.0.0", "dependencies": { "@acme/ui": "workspace:*" } }

// packages/ui/package.json
{ "name": "@acme/ui", "version": "1.0.0" }
```

## Counterexample

```json
// packages/app/package.json
{ "name": "@acme/app", "version": "1.0.0", "dependencies": { "@acme/domain": "workspace:*" } }

// packages/domain/package.json
{ "name": "@acme/domain", "version": "1.0.0", "dependencies": { "@acme/secret": "^1.0.0" } }
```

## Analysis

Manifest selection uses one path membership index for the repository and the
applicable project roots. Applications with the same ordered roots reuse the
workspace selection.

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

Following recall over precision, nothing is silently treated as clean; this rule has no unanalyzable inputs because it judges workspace dependency closure from parsed package manifests, so `options.unanalyzable` has no effect on it.

## Related rules

[`forbidden-dependencies`](forbidden-dependencies.md) enforces equivalent
source-graph boundaries; `workspace-package-cycles`
checks cycles in the workspace package graph.

```yaml
rules:
  - rule: forbidden-workspace-closure
    scope: repository
    options:
      packages: ["@acme/app"]
      forbidden: ["@acme/secret"]
      dependencyTypes: [dependencies, devDependencies]
      lockfile: pnpm-lock.yaml
```

Counterexample:

```json
{
  "name": "@acme/app",
  "dependencies": {
    "@acme/domain": "workspace:*"
  }
}
```

```json
{
  "name": "@acme/domain",
  "dependencies": {
    "@acme/secret": "^1.0.0"
  }
}
```

Compliant example:

```json
{
  "name": "@acme/app",
  "dependencies": {
    "@acme/domain": "workspace:*"
  }
}
```

```json
{
  "name": "@acme/domain",
  "dependencies": {
    "left-pad": "^1.3.0"
  }
}
```

## Fix

Remove the forbidden dependency, move it outside the workspace closure,
or narrow `packages`, `forbidden`, `dependencyTypes`, or `lockfile` so the
rule only covers the packages you actually want to police.

## Suppression

Findings point at `package.json`, so inline
`no-mistakes-disable-*` directives are not available there. Prefer a narrower
rule configuration, or suppress the enclosing file only when the manifest format
can actually carry directives.

## Limitations

A catalog entry that is only a semver range is not walked, because
`linkWorkspacePackages` is not read. `workspace:^1.2.3` is a range, not one of
the three workspace wildcards.

```yaml
# pnpm-workspace.yaml
catalog:
  "@acme/domain": ^1.0.0
```

```json
{
  "dependencies": {
    "@acme/domain": "catalog:"
  }
}
```

Settings owned by a pnpm config dependency cannot be loaded without an install.
This rule does not read `node_modules`. A source whose key does not start with
`./` or `../` is ignored.

```yaml
# pnpm-workspace.yaml
include:
  "@acme/pnpm-policy":
    - catalog
```

## Invalid UTF-8

Workspace package versions read for alias ranges are decoded lossily. Package manifests and the lockfile are still parsed strictly, so an invalid UTF-8 `package.json` is not a parsed manifest.

## Cargo workspaces

Use a separate rule entry for each Cargo policy. Omit `cargo` for the
existing package.json behavior.

```yaml
rules:
  - rule: forbidden-workspace-closure
    scope: repository
    options:
      packages: [worker]
      forbidden: [web-api, "http-client@2.*"]
      cargo:
        manifest: Cargo.toml
        features: []
        allow:
          worker: { normal: [helper] }
          helper: { dev: [web-api] }
          web-api: {}
        requireClassification: true
        checkStale: true
```

Run `no-mistakes check --root . --effort max --format json`. Set
`cargo.manifest` to the workspace manifest relative to the repository root.
Select starting members by package name in `packages`. Match `forbidden`
globs against actual package names or `name@version`, even for renamed
dependencies. Remove the offending edge or split the dependency.

The check follows normal and build dependencies across all target tables.
It includes default features and adds `cargo.features` at each selected
root. Each entry must resolve for every selected root. Use a declared feature,
an implicit optional dependency feature, or a workspace dependency selector
such as `bridge/net`. An explicit `dep:bridge` hides the implicit feature.
Correct unknown entries before interpreting the closure. Dependency features
propagate through workspace paths. Dev-only
edges stay outside production traversal. Use `cargo tree -p worker --edges normal,build --target all`
to compare the graph. Cargo mode reads the adjacent Cargo.lock for
external packages. Keep it current. Only an unmarked legacy lockfile can
encode an explicit `branch = "master"` without a branch selector. When the
same repository has a record with `?branch=master`, the selectorless record
represents the default branch. For a versioned lockfile, refresh the lock if
the selector is missing.

A registry dependency must match the declared registry even when its lockfile
has only one candidate. Declare the index of a named registry in
`[registries.<name>]` in a repository Cargo config discoverable from the workspace.
The rule reports incomplete resolution when the repository config cannot prove
the named index. Config discovery merges ancestor files with deeper files and
follows Cargo config includes; an including file's inline values outrank the
values it includes.

Cargo patch evidence comes from `[patch]` tables in workspace manifests and in
discoverable repository Cargo configuration. Config patches outrank manifest
patches for the same upstream and package. A Git patch must match both the
patched upstream and the locked replacement repository. A patch that names a
registry must match that registry's declared index, including a sparse index.
When a versioned lockfile marks a replacement in `[[patch.unused]]`, that record
does not prove the patch was applied; an independently locked direct Git
dependency can still use the same source. If the remaining evidence is missing
or ambiguous, the rule reports incomplete resolution rather than treating the
closure as clean. Refresh the lockfile after changing registries or patches.

The lockfile records possible external
dependencies across targets and features, so an external chain can be
broader than one machine's build. Ambiguous versions, missing packages
and unsupported local overrides require resolution before trusting a clean
result. The check uses visible repository inputs and does not invoke Cargo.
Resolvers 2 and 3 keep build requests separate from normal requests.
Edition 2024 members can disable inherited defaults under Cargo 1.99 and later.
The check uses those semantics for Edition 2024 manifests.
Omit the JavaScript-only `dependencyTypes` and `lockfile` options.

The optional `allow` map checks direct workspace declarations by real
package name and kind (`normal`, `build`, `dev`), including optional
declarations. An omitted kind allows no direct dependencies of that kind
for a listed member. These permissions never waive a forbidden chain.
`requireClassification` reports members without an entry. `checkStale`
reports permissions without matching declarations or members. Both flags
default to false. Remove obsolete permissions or classify the member with
an explicit entry. Fix declaration findings alongside invalid package or
feature settings. Closure traversal resumes after the root settings are valid.
