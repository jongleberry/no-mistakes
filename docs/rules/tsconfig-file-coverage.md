# `tsconfig-file-coverage`

Requires every tracked TypeScript file (`.ts`, `.mts`, `.cts`, `.tsx`) to be
owned by a tracked tsconfig, or by a reasoned `allow` entry. Ownership is an
explicit `files` entry, a matching `include`, or, when both keys are absent,
TypeScript's implicit include of sources under that config directory, minus
`exclude`. `files` is exclusive only when `include` is absent. This is the
file-universe check: it does not inspect CI or local `tsc` registration. Use
[`tsconfig-gate-coverage`](tsconfig-gate-coverage.md) for that.

The filesystem dispatcher supplies the Git-tracked inventory when a discovery
snapshot is available, so untracked scratch files are ignored. Direct callers
without a snapshot should pass tracked paths themselves.

Tracked `tsconfig.json` / `tsconfig.*.json` files are the candidate programs,
including tsconfigs that a rule `include` filter would otherwise drop. Files
under `node_modules`, `dist`, `.git`, `.next`, `coverage`, `fixtures`,
`target`, or `build` are out of scope. Repositories with no tracked tsconfig
produce no source-coverage findings, so fixtures without compiler config stay
silent.
Configured `allow` and `auxiliaryConfigs` entries are still validated.
`auxiliaryConfigs` entries are not compiler programs: they must not declare
`files`, `include`, `exclude`, or `references`, and their basename defaults to
`tsconfig.dependency-cruiser.json`.

Coverage uses `TsConfigCatalog::project_source_union` and the same
`files`/`include`/`exclude` matcher as `project_source_membership`. It does
not close over the static import graph, so a file imported only by a program
member is still uncovered unless that file is itself owned by a tsconfig.

Counterexample: `orphan.ts` sits next to a program that only includes `src`.

```json
{
  "include": ["src"]
}
```

```ts
export const orphan = 1;
```

```yaml
allow:
  - path: orphan.ts
    reason: generated script excluded from the app program
```

## Why and when

Use this rule when every tracked TypeScript source file must belong to a
compiler program, independent of whether CI happens to run that program.

## What it catches/requires

Every tracked `.ts`, `.mts`, `.cts`, and `.tsx` file must be owned by at least
one tracked tsconfig or a reasoned `allow` entry, using the ownership rules
above.

## Valid example

```json
// tsconfig.json
{"include":["src/**/*.ts"]}
```

```ts
// src/index.ts
export const ok = 1;
```

## Counterexample

```json
// tsconfig.json
{"include":["src"]}
```

```ts
// orphan.ts
export const orphan = 1;
```

The file is tracked beside a config that includes only `src`.

## Limitations

Discovery skips any directory segment named `node_modules`, `dist`, `.git`,
`.next`, `coverage`, `fixtures`, `target`, or `build`. A tracked file under
one of those names is not visible, so it is not reported as uncovered.
`node_modules` was already out of scope; the other names are skipped the same
way.

```text
fixtures/orphan.ts
src/build/orphan.ts
```

Next to a tsconfig whose `include` is `["src"]`, neither file is a finding.

## Related rules

[`tsconfig-gate-coverage`](tsconfig-gate-coverage.md) checks CI and local
typecheck registration; [`tsconfig-alias-folder-mapping`](tsconfig-alias-folder-mapping.md)
checks alias targets.

A missing `allow` path is not a finding of this rule. See the
`unused-allow-entry` note below and
[allow-entry hygiene](../configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/tsconfig-file-coverage.md).
