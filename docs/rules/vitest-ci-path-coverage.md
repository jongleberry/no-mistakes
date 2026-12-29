<!-- cspell:ignore dorny -->
# `vitest-ci-path-coverage`

## Why and when

Use this rule when local Vitest selection is narrower than CI's path-filter
triggers and a changed source file could skip the required test job.

## What it catches/requires

Each configured Vitest project input must be covered by the mapped workflow
filter, including ordered negations and re-inclusions. Target-scoped full-suite
triggers are checked against their named runner projects.

Grouped test includes can expose gaps for existing files and future nested
tests. For example, `src/**/*.@(test|spec).ts` selects `src/a/b.test.ts`.
A filter listing only that file still misses a new test in another folder.
The rule probes a nested path using one group alternative and reports
uncertain coverage if the project rejects that probe.

A filter only helps when its workflow starts. The rule therefore also reads the
`paths` and `paths-ignore` limits of the workflow's file events. When the filter
is in a reusable workflow, the workflows that call it decide when it runs, so
their limits count. Without this, a correct filter that several workflows share
would be reported for every file.

A reusable workflow with no file event of its own that no local workflow
calls (directly, through another uncalled workflow, or in a cycle), or a
workflow whose `on.*.paths` / `on.*.paths-ignore` glob cannot be compiled (on
the workflow itself or on a caller), goes through `options.unanalyzable`
(default `advise`: one advisory per project and filter; `report` makes it a
blocking finding; `ignore` omits it). Its filter may never run, and silence
would hide that.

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

The [saved examples](../../test-cases/rules/vitest-ci-path-coverage/reusable)
show filters in reusable workflows, with callers that do and do not start for
the test files.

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
