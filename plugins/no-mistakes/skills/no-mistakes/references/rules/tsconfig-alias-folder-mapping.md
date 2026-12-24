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

An `extends` that names an npm package (`@scope/tsconfig`) is followed when the
package is installed, also when it links into the repository. Its `paths` and
`baseUrl` are checked like those of a base file, and a finding for such an alias
points into the package's config. When the config has no `paths` from itself or
from any base, the rule reports each package in the chain that is not installed,
or that is installed but cannot be loaded. Install the dependencies before the
check, set `tsconfig` to the config that holds the `paths`, or choose another
[`options.unanalyzable`](#unanalyzable-inputs) policy. A package without
`paths` (such as `@tsconfig/node20`) gives no finding once installed. A
package's `exports` map is followed with the conditions of `require`; when it
gives no file, the package's files are searched.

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
when there is one. `checkExists` defaults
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

## Counterexample

```json
// tsconfig.json
{"compilerOptions":{"paths":{"@api/*":["./src/services/*"]}}}
```

## Fix

Rename the folder or update `compilerOptions.paths` and the mapping together;
then run the resolver check on representative imports. When a finding for a
nested tsconfig also says to set `baseDir`, and the target is the one you meant,
write `baseDir` from the repository root (`web/src`, not `src`) and keep the
target.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

When no config in the `extends` chain defines `paths`, a package in the chain
that is not installed, or that is installed but cannot be loaded, is
unanalyzable: it may hold the `paths`, so the alias mappings were not checked.
`options.unanalyzable` decides what happens in both cases:

- `report` (default): a finding, so `check` exits 1.
- `advise`: an advisory, which does not fail the check.
- `ignore`: nothing is reported for that package.

The policy changes only this. A mismatched alias, and an existing tsconfig that
cannot be loaded for another reason, stay findings under every policy.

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
