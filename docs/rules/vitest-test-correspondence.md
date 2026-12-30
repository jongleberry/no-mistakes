# `vitest-test-correspondence`

Enforces source/test correspondence for Vitest projects.

Counterexample: a source file selected by the rule has no corresponding Vitest
test.

## Why and when

Use this rule when source files should have a predictable nearby Vitest test and
new modules must not silently enter the suite without regression coverage.

## What it catches/requires

Each source selected by the configured Vitest application must have a matching
test stem under the test policy; duplicate stem handling follows
`duplicateStemGroup`.

An index file counts as the source of every test beside it. Tests of a folder are
often named by topic, so `src/billing/invoice.test.ts` next to
`src/billing/index.ts` needs no `invoice.ts`.

## Valid example

```text
src/users.ts
src/users.test.ts
```

## Counterexample

```text
src/users.ts
```

## Limitations

Discovery skips any directory segment named `node_modules`, `dist`, `.git`,
`.next`, `coverage`, `fixtures`, `target`, or `build`. A source file under
one of those names is not visible.

```text
src/build/users.ts
```

That file is not reported when it has no sibling test.

## Related rules

[`vitest-project-mapping`](vitest-project-mapping.md) ensures each test has one
owner; [`require-test-per-subdir`](require-test-per-subdir.md) enforces a
coarser directory-level test presence policy.

For Rust and TS/JS profiles with subject checks, see the separate [`test-correspondence`](test-correspondence.md) rule.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/vitest-test-correspondence.md).

A missing scope such as `missing-source` when only `src` exists is a configuration finding.
An existing empty directory is a valid scope.
