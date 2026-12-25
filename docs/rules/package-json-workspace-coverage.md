# `package-json-workspace-coverage`

## Why and when

Use this rule when every package directory must be declared in the root
workspace list so installs and graph analysis agree.

## What it catches

It reports selected package directories omitted from configured workspace globs,
workspace entries that do not correspond to a package directory, and configured
package roots whose directory does not exist. Unmatched workspace entries are
reported with or without `packageRoots`; package directories are checked only
under a configured root. With `requireNamedPackage: true`, a `package.json`
under `packageRoots` that cannot be read or parsed is reported as
`unanalyzable` on the file, because its `name` field cannot be checked;
workspace coverage is still checked from the directory path. `packageRoots` entries are
literal directories relative to the repository root (globs and paths that
escape the repository root are reported as missing). An existing directory
without a `package.json`—including hidden directories such as `.github`,
directories with no analyzed files, or directories holding only ignored
files—is valid so that any package added there later is checked. `*` does
not match across `/`, so `packages/*` covers `packages/api` and leaves
`packages/group/app` uncovered. Workspace globs also support numeric brace
ranges (such as `shards/shard-{1..2}`) and extglob patterns (such as
`packages/!(ignored)` and `services/svc-*(a|b)`). Each non-negated pattern is checked on its
own: a pattern that matches a package directory is not "unmatched" when a
later `!` exclusion removes that directory from the workspace. Negated
patterns are not reported. An omitted package directory is reported on that package's own `package.json`.
An entry that leaves the root (`../shared`) is not judged: only packages inside
the root are listed.
Unmatched workspace patterns, missing configured package roots, and a `packages`
conflict are attached to `pnpm-workspace.yaml` when that file exists in the
unfiltered file inventory, and otherwise to the root `package.json`. These
findings are reported only when the owning file is in the rule scope. When the
owning file is outside the rule scope, they are not reported and are not moved
to `package.json`.

A root `pnpm-workspace.yaml` may `include` a local `./` or `../` YAML file
that owns `packages`. Patterns in that file are relative to the included
file, then normalized, and a glob that escapes the workspace root is dropped.
`packages` delegated to a local file does not fall back to `["*"]` when the
file omits the key. The same setting in the root file and a local include is
a conflict: the check reports that `packages` is claimed twice and does not
guess which list wins. Coverage is still judged against the root file's own
`packages` list, so a directory that list omits stays a finding. An omitted
`packages` key with no local include still means `["*"]`.

## Valid example

A package beneath `packages/*` with a matching root workspace glob passes.

```json
// package.json
{ "name": "root", "private": true, "workspaces": ["packages/*"] }

// packages/web/package.json
{ "name": "web", "version": "1.0.0" }
```

## Related rules

[`package-json-nested-workspace-coverage`](package-json-nested-workspace-coverage.md)
checks nested workspace declarations; [`strict-package-layout`](strict-package-layout.md)
checks each package's internal layout.

## Counterexample

```json
// package.json
{ "name": "root", "private": true, "workspaces": ["packages/missing"] }

// packages/web/package.json
{ "name": "web", "version": "1.0.0" }
```

## Limitations

Settings owned by a pnpm config dependency cannot be loaded without an install.
This rule does not read `node_modules`. A source whose key does not start with
`./` or `../` is ignored. When `packages` is delegated only to that kind of
source, the omitted-packages default `["*"]` stays in effect.

```yaml
# pnpm-workspace.yaml
include:
  "@acme/pnpm-policy":
    - packages
```

Unused explicit exception entries produce non-failing `unused-allow-entry` advisories by default when their complete selector scope was checked. Remove stale entries; narrowed or unproven scopes stay silent. An entry is used only when it suppresses a finding, and overlapping exceptions are all credited.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/package-json-workspace-coverage.md).
