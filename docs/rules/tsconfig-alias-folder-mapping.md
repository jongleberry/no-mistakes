# `tsconfig-alias-folder-mapping`

Enforces consistency between TypeScript path aliases and target folders.

Counterexample: `@api/*` pointing to a folder that does not exist or does not
match the alias prefix policy.

## Why and when

Use this rule when aliases are part of the repository's import contract and
must continue to point at real, intentionally named folders.

## What it catches/requires

Each configured alias prefix must map to the configured target root/folder and
match the declared prefix policy. A target is judged by the folder it names, not
by its spelling: it is resolved as TypeScript resolves it, from `baseUrl`, or
without one from the folder of the config that defines `paths`, with
`${configDir}` meaning the folder of the checked config. The result is compared
with `baseDir/root` as a path from the repository root, so `baseDir` is relative
to the repository root even for a nested tsconfig, and a target outside the
repository matches no mapping.

For alias `@api/<suffix>` under root `src/api`,
accepted targets are `src/api/<suffix>`, `src/api/<suffix>.<ext>`, and
`src/api/<suffix>/index.<ext>`. The bare alias `@api` belongs to the same
mapping and leads into its folder: it names `src/api` itself or anything inside
it, so an entry file need not be called `index`. Wildcards such as `@api/<dir>/*` also accept
`src/api/<dir>/*.<ext>` alongside `src/api/<dir>/*`. Extensions are nonempty
filename suffixes, including compound suffixes such as `d.ts`; they cannot add
another directory or wildcard. Mismatched roots, names, and wildcard shapes
remain findings. Missing targets are findings when `checkExists` is enabled.
An existing tsconfig that cannot be loaded is a finding, because its alias
mappings were not checked. A missing tsconfig path is not.

Aliases that an installed npm package provides through `extends` are checked
like the repository's own. When nothing else defines `paths`, a package that is
missing or cannot be loaded, or a base that starts with `${configDir}` (which
TypeScript does not expand in `extends`), may hold them, so the aliases cannot
be judged. That is a finding by default, so that a run without installed
dependencies or with an unsupported `extends` base does not look clean, and it
follows the rule's policy for unanalyzable inputs.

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

## Related rules

[`tsconfig-file-coverage`](tsconfig-file-coverage.md) checks file membership;
[`required-entrypoint-reachability`](required-entrypoint-reachability.md)
checks runtime loading rather than alias naming.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/tsconfig-alias-folder-mapping.md).
