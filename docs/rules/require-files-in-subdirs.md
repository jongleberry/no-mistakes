# `require-files-in-subdirs`

Requires each matching subdirectory to contain configured files.

Counterexample: `packages/api/` without a `README.md`.

## Why and when

Use this rule for package or service directories that must be self-describing
and expose a predictable entrypoint contract.

## What it catches/requires

Each directory selected by `packages` must contain every `requiredFiles` entry
and at least one file from each `requireAnyOf` group. Each `root` is
normalized before the scan: `./`, empty segments, and in-repo `..` collapse,
so `services/../packages` is `packages`. A root that leaves the repository,
such as `..`, is one finding on the config file at line 1
(`..: configured root escapes the repository`). The parent directory is not
scanned.

## Valid example

```text
packages/api/README.md
packages/api/package.json
packages/api/src/index.ts
```

## Counterexample

```text
packages/api/package.json
```

The directory is missing its required README and entrypoint alternative.

## Related rules

[`required-local-docs`](required-local-docs.md) enforces colocated docs, while
[`strict-package-layout`](strict-package-layout.md) validates package shape.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/require-files-in-subdirs.md).
