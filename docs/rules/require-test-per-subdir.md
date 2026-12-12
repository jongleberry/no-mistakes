# `require-test-per-subdir`

Requires at least one matching test file in each first-level subdirectory.

Counterexample: `src/payments/` with source files but no tests.

## Why and when

Use this rule for source trees where every first-level feature directory should
carry at least one local regression test.

## What it catches/requires

Each first-level subdirectory that contains any discovered file must contain
at least one file whose name matches `testGlob`. The match is against the
file name, not the relative path. Files directly in the root do not create a
subdirectory requirement. Roots are normalized before the scan: `./`, empty
segments, and in-repo `..` collapse, so `services/../agents` is `agents`. A
root that leaves the repository, such as `..`, is one finding on the config
file at line 1 (`..: configured root escapes the repository`). The parent
directory is not scanned.

## Valid example

```text
src/payments/charge.ts
src/payments/charge.test.ts
```

## Counterexample

```text
src/payments/charge.ts
```

## Related rules

[`require-storybook-stories`](require-storybook-stories.md) covers component
stories; [`vitest-test-correspondence`](vitest-test-correspondence.md) checks
source/test correspondence for configured Vitest projects.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/require-test-per-subdir.md).
