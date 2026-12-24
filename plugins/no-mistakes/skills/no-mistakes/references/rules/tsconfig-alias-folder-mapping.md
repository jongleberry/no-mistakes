# `tsconfig-alias-folder-mapping`

Enforces consistency between TypeScript path aliases and target folders.

```yaml
rules:
  - rule: tsconfig-alias-folder-mapping
    scope: repository
    options:
      tsconfig: tsconfig.json
      baseDir: src
      mappings:
        - prefix: "@api"
          root: api
```

Counterexample: `@api/*` pointing to a folder that does not exist or does not
match the alias prefix policy.

Fix: update `compilerOptions.paths` or rename folders to match.

## Why and when

Use this rule when aliases are part of the repository's import contract and
must continue to point at real, intentionally named folders.

## What it catches/requires

Each configured alias prefix must map to the configured target root/folder and
match the declared prefix policy. For alias `@api/<suffix>` under root `src/api`,
accepted targets are `src/api/<suffix>`, `src/api/<suffix>.<ext>`, and
`src/api/<suffix>/index.<ext>`. The bare alias `@api` belongs to the same
mapping: it must name `src/api`, `src/api.<ext>` or a path anywhere below
`src/api` (such as `src/api/client.ts` or `src/api/client`), without a wildcard. Wildcards such as `@api/<dir>/*` also accept
`src/api/<dir>/*.<ext>` alongside `src/api/<dir>/*`. Extensions are nonempty
filename suffixes, including compound suffixes such as `d.ts`; they cannot add
another directory or wildcard. Mismatched roots, names, and wildcard shapes
remain findings. Missing targets are findings when `checkExists` is enabled.
An existing tsconfig that cannot be loaded is a finding, because its alias
mappings were not checked. A missing tsconfig path is not.

## Options and defaults

`tsconfig` identifies the config to inspect. `baseDir` is a folder relative to
the repository root (not to the tsconfig), and `mappings` supplies
`prefix`/`root` pairs under it; `./src` and `src/` mean `src`. Each target is
resolved from `baseUrl`, or without one from the folder of the config that
defines `paths` (also when inherited through `extends`), with `${configDir}`
meaning the folder of the checked config. So `./`, `../` and, with `baseUrl`, a
plain path give the same answer when they name the same folder. A target outside
the repository matches no mapping. A finding writes the expected target as it
must stand in that tsconfig: with `./` or `../` when there is no `baseUrl`, plain
when there is one. When the targets are right but `baseDir` was written relative
to the tsconfig, it names the `baseDir` or `root` to set instead; see the
[nested example](#nested-tsconfig). `checkExists` defaults
to `false`; enable it to require that TypeScript can find each target. A literal
target must be a file named with its extension, a module found by adding a
TypeScript or JavaScript source extension (`users` for `users.ts`), a `.js`,
`.jsx`, `.mjs` or `.cjs` name whose TypeScript source or declaration file exists
(`client.js` for `client.ts`, `panel.jsx` for `panel.tsx`, `.mjs` for `.mts`,
`.cjs` for `.cts`), or a
directory where the target is the extensionless `src/api/<suffix>` itself (for a
bare alias, also any folder below `src/api`). Wildcard targets need their parent
directory to exist. A wildcard
with an extension does not require a matching file. These are explicit policy
options; there are no inferred alias conventions.

Unknown fields in `mappings` entries are configuration errors.

## Valid example

```json
// tsconfig.json
{
  "compilerOptions": {
    "paths": {
      "@api": ["./src/api/index.ts"],
      "@api/*": ["./src/api/*"],
      "@api/email": ["./src/api/email/index.ts"],
      "@api/task": ["./src/api/task.ts"],
      "@api/jobs/*": ["./src/api/jobs/*.ts"]
    }
  }
}
```

With `baseDir: src` and `mappings: [{prefix: "@api", root: "api"}]`, the
aliases and targets agree. Findings point to the actual `paths` entry line.
For inherited paths, the file and line belong to the configuration that defines
the winning `paths` block, including the last occurrence of duplicate keys.
Rule include/exclude filters still select the configured `tsconfig` path.

### Nested tsconfig

`baseDir` starts at the repository root, also when the tsconfig is in a
subfolder. For code in `web/`:

```yaml
- rule: tsconfig-alias-folder-mapping
  scope: repository
  options:
    tsconfig: web/tsconfig.json
    baseDir: web # not "."
    mappings:
      - { prefix: "@", root: "" }
```

```json
// web/tsconfig.json
{ "compilerOptions": { "paths": { "@/*": ["./*"] } } }
```

With `baseDir: .` the finding says `set baseDir: web`: change the rule entry and
keep the target. The folders on disk decide this for each mapping, here for one
with `root: api`:

| Folders on disk | The finding proposes |
| --- | --- |
| only `web/api` | to keep the target and set the option |
| only `api` | only another target, because the alias leads nowhere |
| both, or neither | both ways out; pick the one that leads to the folder you mean |

The option is `baseDir` when the whole entry moves with it. When another mapping
stays where it is, such as `@shared` for a neighbor package, `baseDir` would break
that one. The finding then names a `root` for the one mapping, such as
`root: web/src for @app`:

```yaml
- rule: tsconfig-alias-folder-mapping
  scope: repository
  options:
    tsconfig: web/tsconfig.json
    baseDir: .
    mappings:
      - { prefix: "@app", root: web/src }
      - { prefix: "@shared", root: shared }
```

A `baseDir` relative to `baseUrl` is found too: for `baseUrl: ./src` in `web/`,
code in `web/src` needs `baseDir: web/src`. The finding then names both ways out,
also when the folder exists only below the `baseDir` it proposes.

When one mapping has a target in each folder, no option is right for both, and
the finding proposes only another target.

## Counterexample

```json
// tsconfig.json
{"compilerOptions":{"paths":{"@api/*":["./src/services/*"]}}}
```

## Fix

When a finding for a nested tsconfig says to set `baseDir` or a `root`, and the
target is the one you meant, set the value it names (`web/src`, not `src`) and
keep the target. Otherwise rename the folder or update
`compilerOptions.paths` and the mapping together. Then run the resolver check on
representative imports.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

Following recall over precision, nothing is silently treated as clean; this rule has no unanalyzable inputs because it compares parsed tsconfig `paths` entries with the file inventory, so `options.unanalyzable` has no effect on it.

## Suppression

Adjust `mappings` for generated or package-provided aliases. Use a file
directive only for a config owned by another tool.

In a JSONC config, put `// no-mistakes-disable-next-line
tsconfig-alias-folder-mapping: reason` on the line immediately before an alias
entry to suppress only that entry. For inherited paths, put the directive in
the defining config alongside the entry.

## Related rules

[`tsconfig-file-coverage`](tsconfig-file-coverage.md) checks file membership;
[`required-entrypoint-reachability`](required-entrypoint-reachability.md)
checks runtime loading rather than alias naming.
