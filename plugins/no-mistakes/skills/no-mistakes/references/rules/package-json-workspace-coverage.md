# `package-json-workspace-coverage`

## Why and when

Use this rule when every package directory must be declared in the root
workspace list so installs and graph analysis agree.

## What it catches

It reports selected package directories omitted from configured workspace globs,
workspace entries that do not correspond to a package directory, and configured
`packageRoots` entries whose directory does not exist. `packageRoots` entries
are literal directories relative to the repository root (globs and paths that
escape the repository root are reported as missing). An existing directory
without a `package.json`—including hidden directories such as `.github`,
directories with no analyzed files, or directories holding only ignored
files—is valid so that any package added there later is checked. `*` does
not match across `/`, so `packages/*` covers `packages/api` and leaves
`packages/group/app` uncovered. Each non-negated pattern is checked on its
own: a pattern that matches a package directory is not "unmatched" when a
later `!` exclusion removes that directory from the workspace. Negated
patterns are not reported. An omitted package directory is reported on that package's own `package.json`.
With `requireNamedPackage: true`, a `package.json` under `packageRoots` that
cannot be read or parsed is reported as `unanalyzable` (controlled by
`options.unanalyzable`) because its `name` field is not checked; workspace
coverage is still checked from the directory path.
An entry that leaves the root (`../shared`) is not judged: only packages inside
the root are listed.
Unmatched workspace patterns, missing `packageRoots` entries, and a `packages`
conflict are attached to `pnpm-workspace.yaml` when that file exists in the
unfiltered file inventory, and otherwise to the root `package.json`. Workspace
pattern existence checks use the unfiltered file inventory; `packageRoots`
existence checks the directory on disk under the repository root. These
findings are reported only when
the owning file is in the rule scope. When the owning file is outside the rule
scope, they are not reported and are not moved to `package.json`.

A root `pnpm-workspace.yaml` may `include` a local `./` or `../` YAML file
that owns `packages`. Patterns in that file are relative to the included
file, then normalized, and a glob that escapes the workspace root is dropped.
`packages` delegated to a local file does not fall back to `["*"]` when the
file omits the key. The same setting in the root file and a local include is
a conflict: the check reports that `packages` is claimed twice and does not
guess which list wins. Coverage is still judged against the root file's own
`packages` list, so a directory that list omits stays a finding. An omitted
`packages` key with no local include still means `["*"]`.

## Options and defaults

`packageRoots` lists literal directories relative to the repository root whose
package directories must be covered (existing directories with no `package.json`
are fine), `allowlist` names intentional non-workspace package manifests (it does not hide
unmatched patterns, missing `packageRoots` or a `packages` conflict), and
`requireNamedPackage` defaults to `false`.
Without `packageRoots`, the rule still reports workspace entries that match no
package directory and `packages` conflicts, but checks no package directory.
The rule reads the repository workspace configuration; it has no
`workspaceFile` or `workspaceField` rule options. Shared rule `include`/`exclude`
filters still apply.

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
checks nested workspace declarations; `strict-package-layout`
checks each package's internal layout.

## Counterexample

```json
// package.json
{ "name": "root", "private": true, "workspaces": ["packages/missing"] }

// packages/web/package.json
{ "name": "web", "version": "1.0.0" }
```

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

A single leading UTF-8 byte order mark in `package.json` is accepted.

With `requireNamedPackage: true`, a selected, non-allowlisted `package.json`
under `packageRoots` that cannot be read or parsed produces one
`unanalyzable` diagnostic (`target: "unanalyzable"`) stating that its `name`
field is not checked. Workspace coverage is still checked from the directory
path, so an uncovered broken manifest also gets the ordinary coverage finding
(which still fails under `advise` and `ignore`).

`options.unanalyzable` uses the shared analysis policy: `report` (default)
emits a failing finding, `advise` emits a non-failing advisory, and `ignore`
omits the diagnostic. File suppression runs before policy routing: a
malformed manifest can carry a leading
`// no-mistakes-disable-file package-json-workspace-coverage` directive to
suppress its diagnostic.

Without `requireNamedPackage`, manifests under `packageRoots` are not parsed
and no `unanalyzable` diagnostic is emitted. Broken manifests named in
`allowlist` are not reported as `unused-allow-entry`.

## Suppression

Workspace manifest findings are file-level. Prefer narrowing `packageRoots` or
the workspace selection for a deliberate exceptional package.

Reports package directories under configured roots that are not covered by the
repository workspace config.

```yaml
rules:
  - rule: package-json-workspace-coverage
    scope: repository
    options:
      packageRoots: [packages]
      requireNamedPackage: true
```

`requireNamedPackage: true` reports manifests that omit `name` or set an empty
`"name": ""` instead of skipping them.

Counterexample: `packages/api/package.json` exists, but the root `workspaces`
or `pnpm-workspace.yaml` patterns do not include `packages/api`. An unnamed
`package.json` (`{}` or `"name": ""`) is also a finding when
`requireNamedPackage` is true.

## Fix

Add the package directory to the workspace patterns, move the package
outside the configured package roots, remove `packageRoots` entries whose
directory does not exist, or add a deliberate `allowlist` entry.
For unnamed manifests, set a non-empty `name`.
For a manifest that cannot be parsed, fix the file (JSON allows no comments),
or leave out a template with the rule entry's `exclude` or `allowlist`.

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
`ignore` omits them. See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

With `reportUnusedAllowEntries: report` or `advise`, literal `allowlist` paths also
produce `unused-allow-entry` when the literal path is absent from both the
request inventory and disk, within the application's configured scope. Remove
the entry or fix its path. Existing excluded or ignored files and empty glob
matches stay silent; narrowed runs do not audit paths outside their scope.
See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).
