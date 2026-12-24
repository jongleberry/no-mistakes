# `forbidden-workspace-closure`

Reports when a configured workspace package can reach a forbidden dependency
through its package.json or configured Cargo dependency closure.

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
When `lockfile` names `package-lock.json` / `npm-shrinkwrap.json` (v2/v3),
`yarn.lock` (Berry), or text `bun.lock`, transitive workspace closure follows
that lockfile's workspace importers and resolved aliases. npm v1, Yarn Classic
v1 (which lack workspace importers), binary `bun.lockb`, malformed lockfiles,
and missing workspace importers are reported as findings rather than silently
skipped.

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

## Related rules

[`forbidden-dependencies`](forbidden-dependencies.md) enforces equivalent
source-graph boundaries; [`workspace-package-cycles`](workspace-package-cycles.md)
checks cycles in the workspace package graph.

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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/forbidden-workspace-closure.md).

## Cargo build boundaries

A queue worker can compile an entire web API without importing it. A normal
dependency on a helper that builds the API is enough. Even a renamed
dependency such as `transport` still brings in the same API crate. Checking
the manifest chain catches this cost before it spreads across the workspace.

An opt-in Cargo policy reports a path such as `worker -> helper -> web-api`.
Allowing the worker to depend directly on the helper leaves the transitive
boundary in force. A helper that uses the API only in its own development
tests is a valid counterexample. If the helper also needs the API in its
production build, that production path still counts.

A lockfile distinguishes otherwise identical package names across versions
and sources. A stale entry for the right version from a different registry
can otherwise hide a forbidden transitive dependency. The rule also keeps
explicit Git branches distinct from default branches when the lock records both.
Cargo patch evidence comes from manifests, repository configuration, and the
lockfile's unused-patch records. When the evidence needed to resolve a path is
missing or ambiguous, the rule reports incomplete resolution so that a broken
check cannot look like a clean build.

For includes outside the repository, the rule checks file metadata only.
A missing optional include preserves inherited settings, even when a regular
file blocks the path to it. A missing required include or a lookup that cannot
establish whether the file exists makes the closure incomplete. A present
file can override inherited settings, but a later inline registry index still
proves a direct match. Reproducing the result requires the same external path
availability, regardless of file contents.

A misspelled feature can leave the very dependency under review disabled.
The rule validates feature requests before traversal so a configuration
error cannot produce a misleading clean result. Direct-dependency permission
findings still apply when root selection or feature validation fails.
