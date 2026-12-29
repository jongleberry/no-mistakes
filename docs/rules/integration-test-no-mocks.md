# `integration-test-no-mocks`

A named Bun project selects its own test files, including tests that use globals.
A Vitest project with the same name can cover different files. For example,
a Bun-only check skips a file that belongs only to Vitest.

## Why and when

Use this rule when an integration-test directory is expected to exercise real
boundaries instead of a unit-test substitute.

## What it catches

It catches configured mock-library imports in selected integration tests while
retaining explicit allowlists.

## Valid example

An integration test that calls its real database/API boundary without a mocked
module passes.

```ts
// web/integration-tests/users.test.ts
import { db } from '../db';
test('loads', async () => { await db.query('select 1'); });
```

## Counterexample

```ts
// web/integration-tests/users.test.ts
import { setupServer } from 'msw/node';
```

## Related rules

[`module-mock-boundary`](../eslint-rules/module-mock-boundary.md) governs
file-local ESLint mock policy; [`vitest-mock-test-file-naming`](../eslint-rules/vitest-mock-test-file-naming.md)
labels module-mocking tests. [`forbidden-calls`](forbidden-calls.md) bans
binding-aware mock helper invocations such as `vi.mock()` and `vi.spyOn()`.

Bans configured mocking libraries in integration tests.

Counterexample: an integration test imports `msw/node` to replace production
behavior with a mock.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/integration-test-no-mocks.md).
