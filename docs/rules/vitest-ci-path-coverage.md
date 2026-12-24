<!-- cspell:ignore dorny -->
# `vitest-ci-path-coverage`

## Why and when

Use this rule when local Vitest selection is narrower than CI's path-filter
triggers and a changed source file could skip the required test job.

## What it catches/requires

Each configured Vitest project input must be covered by the mapped workflow
filter, including ordered negations and re-inclusions. Target-scoped full-suite
triggers are checked against their named runner projects.

The workflow itself must also run for the change. Many repositories keep the
filter in a reusable workflow, which never starts by itself, so the triggers of
the workflows that call it decide. A filter in a reusable workflow that nothing
calls is reported once, because it may never run.

## Valid example

```yaml
# .github/workflows/ci.yml
name: CI
on: pull_request
jobs:
  detect-changes:
    runs-on: ubuntu-latest
    steps:
      - uses: dorny/paths-filter@v3
        id: filter
        with:
          filters: |
            shared:
              - 'ts-shared/**'
```

```ts
// ts-shared/utils/index.test.ts
import { it } from 'vitest';
import { add } from './index.mts';

it('adds values', () => add(1, 1));
```

```ts
// ts-shared/utils/index.mts
export const add = (left: number, right: number) => left + right;
```

The filter covers `ts-shared/**/*.test.ts` and its source inputs.

## Counterexample

```yaml
# .github/workflows/ci.yml
name: CI
on: pull_request
jobs:
  detect-changes:
    runs-on: ubuntu-latest
    steps:
      - uses: dorny/paths-filter@v3
        id: filter
        with:
          filters: |
            shared:
              - 'ts-shared/*/package.json'
```

```ts
// ts-shared/utils/index.test.ts
import { it } from 'vitest';
import { add } from './index.mts';

it('adds values', () => add(1, 1));
```

```ts
// ts-shared/utils/index.mts
export const add = (left: number, right: number) => left + right;
```

This misses a nested `ts-shared/utils/index.mts` change selected locally.

## Limitations

Discovery skips any directory segment named `node_modules`, `dist`, `.git`,
`.next`, `coverage`, `fixtures`, `target`, or `build`, so those files are not
compared with CI path filters. With a Vitest include of `src/**/*.test.ts`,
`src/build/widget.test.ts` is not reported.

## Related rules

[`vitest-project-mapping`](vitest-project-mapping.md) assigns each test to one
project; [`tsconfig-gate-coverage`](tsconfig-gate-coverage.md) performs the
analogous CI/local gate check for TypeScript configs.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/vitest-ci-path-coverage.md)
