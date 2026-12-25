# `pnpm-release-age-policy`

Flags drift between pnpm `minimumReleaseAgeExclude` (or Bun `bunfig.toml`
`[install].minimumReleaseAge` / `minimumReleaseAgeExcludes` when `bunfigPath`
is configured), the exemption registries in the rule's YAML options, Dependabot
npm `cooldown.exclude`, and the active package graph.

Lockfile presence uses package keys from every YAML document in `pnpm-lock.yaml`
(or `bun.lock` when `bunfigPath` is configured).
A selector that appears only as a pnpm 12 config dependency still counts as present.
A lockfile that cannot be parsed, or whose leading document is not an env
lockfile, is reported instead of treating every package as absent.

When `bunfigPath` is set, the rule parses `bunfig.toml` as TOML and checks
`[install].minimumReleaseAge` (requiring a positive integer in seconds or a Bun
1.5 duration string such as `"3d"`, `"72h"`, `"30m"`, `"60s"`, or `"1w"`) and
`[install].minimumReleaseAgeExcludes` (supporting exact package names, package
globs, and version-pinned `package@version` exclusions). `workspaceYaml` and
`bunfigPath` cannot both be set.

Each `temporaryGroups` entry requires at least one exact `package@version`
selector, a non-empty reason, and a canonical UTC
`eligibleForRemovalAt` timestamp (`YYYY-MM-DDTHH:mm:ssZ`). The timestamp is
audit metadata, so an elapsed date does not fail CI. `temporarySelectors`
remains supported for compatibility, but a selector may appear only once across
the flat list and all groups.

## Why and when

Use this rule when a workspace delays newly published packages to reduce supply
chain risk but still needs an auditable exception process for first-party and
temporary releases.

## What it catches/requires

The policy is checked once any registry is set, including `scopedPrefixes`
alone. The configured policy must agree across pnpm workspace settings, Dependabot
cooldown exclusions, package manifests, and the active lockfile. Temporary
exceptions must identify a package version, reason, and removal date. A local
`include` that owns `minimumReleaseAgeExclude` supplies that list. When the
root workspace file and the included file both claim the setting, the check
reports the conflict and skips the policy comparison for that list.

Every active package under a `scopedPrefixes` prefix must be in
`permanentPackages`, because first-party releases are the ones that should not
wait. A `workspace:`, `link:` or `file:` dependency is never downloaded, so it
needs no entry, and nor does a `catalog:` dependency whose catalog holds one of
those. A name that any manifest or lockfile entry takes from a
registry still does. A range in `peerDependencies` downloads nothing by
itself, so it does not count as taking the name from a registry when another
entry names it locally.

One limit: Bun also takes a workspace package from a plain range such as `*` or
`^1.0.0`. The rule reads that as a registry range and still asks for the entry.

### Package-name patterns

The registry, pnpm `minimumReleaseAgeExclude`, and Dependabot npm
`cooldown.exclude` use the same package-name matcher. `*` matches any
sequence of characters, `?` matches one character, and a leading `!`
negates that entry. All other characters are literal. The matcher evaluates
each entry independently against the whole package name, including any scope
and its `/`. Quote YAML patterns.

Either a literal name or a matching glob in each exclusion list can cover a
registered permanent package. An exclusion glob is reported if it covers no
registered permanent package or matches any lockfile package outside the
permanent registry. Temporary entries still require exact `package@version`
selectors in pnpm. A temporary selector authorizes only that package version.

### Dependabot entries

The Dependabot comparison reads `.github/dependabot.yml`, or
`.github/dependabot.yaml` when the first file is absent. `dependabotPath`
selects another file explicitly. Every npm update entry that covers the
repository root is compared: `directory: /`, a `directories` item of `/`, or a
`directories` glob whose match includes the root. GitHub supports globbing and
`*` only in `directories`; `directory` remains a single literal path. Entries
for other ecosystems or only for other directories do not count for the root.
When several entries cover the root, each `cooldown.exclude` list must cover
the registry independently. YAML merge keys are applied before the cooldown is
read. An entry with `open-pull-requests-limit: 0` turns version updates off
and is not compared. A root entry without `cooldown` is reported because
GitHub delays version updates by three days by default, so a first-party
package is delayed unless the cooldown excludes it. An entry with
`default-days: 0` delays nothing and is not compared, unless a
`semver-major-days`, `semver-minor-days` or `semver-patch-days` above 0 still
delays some updates. `cooldown.include` is
read. An empty or absent `include` list delays every package. When the list
has entries, only the listed names are delayed at all, so a registered package
outside `include` needs no exclusion, while one named by `include` must still
appear in `exclude`.

## Valid example

The `@acme/*` pattern covers both locked `@acme` packages. The exact
permanent and temporary entries cover the other exclusions.

```yaml
# pnpm-workspace.yaml
minimumReleaseAgeExclude:
  - acme-lib
  - '@acme/*'
  - demo-temporary-package@9.9.9
```

```yaml
# .github/dependabot.yml
updates:
  - package-ecosystem: npm
    directory: /
    cooldown:
      exclude:
        - acme-lib
        - '@acme/*'
```

```json
// package.json
{ "dependencies": { "acme-lib": "1.0.0", "@acme/core": "1.0.0", "@acme/cli": "1.0.0" } }
```

```yaml
# pnpm-lock.yaml
lockfileVersion: '9.0'
packages:
  'acme-lib@1.0.0':
    resolution: {}
  '@acme/core@1.0.0':
    resolution: {}
  '@acme/cli@1.0.0':
    resolution: {}
  'demo-temporary-package@9.9.9':
    resolution: {}
```

## Counterexample

With the same registry and lockfile, this pnpm list exempts
`demo-temporary-package` for every version through `demo-*`. The registry
authorizes only `demo-temporary-package@9.9.9`. Dependabot also leaves
`@acme/cli` uncovered.

```yaml
# pnpm-workspace.yaml
minimumReleaseAgeExclude:
  - acme-lib
  - '@acme/*'
  - 'demo-*'
```

```yaml
# .github/dependabot.yml
updates:
  - package-ecosystem: npm
    directory: /
    cooldown:
      exclude:
        - acme-lib
        - '@acme/core'
```

```json
// package.json
{ "dependencies": { "acme-lib": "1.0.0", "@acme/core": "1.0.0", "@acme/cli": "1.0.0" } }
```

```yaml
# pnpm-lock.yaml
lockfileVersion: '9.0'
packages:
  'acme-lib@1.0.0':
    resolution: {}
  '@acme/core@1.0.0':
    resolution: {}
  '@acme/cli@1.0.0':
    resolution: {}
  'demo-temporary-package@9.9.9':
    resolution: {}
```

## Related rules

[`pnpm-overrides-ban`](pnpm-overrides-ban.md) prevents version forcing, and
[`version-pin-consistency`](version-pin-consistency.md) checks other structured
version sources against their anchors.

## Limitations

Settings owned by a pnpm config dependency cannot be loaded without an install.
This rule does not read `node_modules`. A source whose key does not start with
`./` or `../` is ignored, so a `minimumReleaseAgeExclude` list that exists
only there is not the list this rule compares.

```yaml
# pnpm-workspace.yaml
include:
  "@acme/pnpm-policy":
    - minimumReleaseAgeExclude
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/pnpm-release-age-policy.md).
