# `pnpm-overrides-ban`

Ban pnpm dependency version overrides. `packageExtensions` remains allowed
because it corrects dependency metadata without forcing versions.

Counterexample: `pnpm-workspace.yaml` with a top-level `overrides` map, a
workspace `package.json` with top-level `overrides` or `pnpm.overrides`, or a
root `package.json` with `resolutions`.

## Why and when

Use this rule in workspaces where reproducible dependency resolution matters
more than forcing a transitive version from the root manifest.

## What it catches/requires

It rejects pnpm `overrides` in `pnpm-workspace.yaml` and workspace manifests,
including `pnpm.overrides`. It also rejects `resolutions` in a root
`package.json` (the one at the analysis root, or beside a
`pnpm-workspace.yaml`), which pnpm 10 applies as overrides. pnpm 11 and later
ignore that field, and no pnpm version applies a member's, so a workspace
member's `resolutions` is not reported. A local `include` of `./` or `../` YAML that owns
`overrides` is read from the workspace root, and an `overrides` map that
exists only in that file is banned the same way. When the root file and a
local include both claim `overrides`, every file that defines the key is
reported and the check also reports that the setting is claimed twice.
`packageExtensions` remains allowed because it describes missing metadata
rather than selecting a version.

## Valid example

```yaml
# pnpm-workspace.yaml
packageExtensions:
  "react-dom@*":
    peerDependencies:
      react: "*"
```

## Counterexample

```yaml
# pnpm-workspace.yaml
overrides:
  lodash: 4.17.21
```

## Related rules

[`version-pin-consistency`](version-pin-consistency.md) keeps intentional pins
in sync, while [`production-dependency-declarations`](production-dependency-declarations.md)
checks that runtime imports are declared in the right field.

## Limitations

Settings owned by a pnpm config dependency cannot be loaded without an install.
This rule does not read `node_modules`. A source whose key does not start with
`./` or `../` is ignored, so an `overrides` map that exists only there is not
a finding.

```yaml
# pnpm-workspace.yaml
include:
  "@acme/pnpm-policy":
    - overrides
```

`packageConfigs.<name>.overrides` is applied by pnpm only when
`sharedWorkspaceLockfile` is false. This rule does not read `packageConfigs`.

```yaml
# pnpm-workspace.yaml
sharedWorkspaceLockfile: false
packageConfigs:
  "@acme/app":
    overrides:
      lodash: 4.17.21
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/pnpm-overrides-ban.md).
