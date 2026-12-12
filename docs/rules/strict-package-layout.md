# `strict-package-layout`

Enforces configured package directory layout.

Counterexample: a package containing disallowed files or subdirectories.

## Why and when

Use this rule when every workspace package should expose a small, predictable
surface and keep tests, source, and metadata in known directories.

## What it catches/requires

Each configured package must keep source files and subdirectories within the
declared layout; `allowedRootFiles` permits root-level files but does not
require them to exist. Use [`require-files-in-subdirs`](require-files-in-subdirs.md)
to require named files. Test patterns identify test files for the
test-directory policy. `root` is lexically normalized before
it is compared to files, so `./packages` and `packages/../packages` select the
same tree as `packages`. A root that normalizes outside the repository selects
nothing.

## Valid example

```text
packages/api/package.json
packages/api/README.md
packages/api/src/index.ts
packages/api/__tests__/index.test.ts
```

## Counterexample

```text
packages/api/tmp/debug.ts
packages/api/index.js
```

These paths violate the configured root/subdirectory and extension policy.

## Related rules

[`require-files-in-subdirs`](require-files-in-subdirs.md) requires named files;
[`production-dependency-declarations`](production-dependency-declarations.md)
checks runtime dependency fields.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/strict-package-layout.md).
