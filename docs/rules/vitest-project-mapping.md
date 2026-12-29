# `vitest-project-mapping`

Requires every selected Vitest test file to map to exactly one statically
configured Vitest project.

Vitest mapping, test plans and CI input selection share grouped include and
exclude matching. For example, `src/**/(*.)+(spec|test).+(ts|js)` selects
`src/lantern.test.ts` and skips `src/lantern.helper.ts`. Two projects with
that include both own the test. An unreadable group makes selection incomplete.

The directory containing the config is literal, so a config under
`packages/(web)` owns files there. Within an authored include or exclude,
a single `*` stops at the next slash. For example, `src/*.test.ts` leaves
`src/a/b.test.ts` unmapped as an include and keeps it eligible as an exclude.
`src/**/*.test.ts` reaches both levels.

Counterexample: a test file matches no Vitest project include glob, or it
matches multiple project include globs after excludes are applied.

A file that imports `test`, `it` or `describe` from `bun:test` belongs to Bun,
even under a local alias. Running it with Vitest can fail before collection.
The rule skips these files unless they also import a Vitest test API.
Type-only imports and `expect` alone do not establish Bun ownership.

## Why and when

Use this rule when each Vitest test needs one owning project for deterministic
commands, environment setup, and CI selection.

## What it catches/requires

Every selected test must match exactly one project include/exclude policy after
normalization; matching none or several projects is a finding. A script file
under `__tests__/` without a test name (`.test.` or `.spec.`) can be a helper: it
is a finding only when several projects match it.

A spec can belong to Playwright even when it has the same suffix as a Vitest
test. Files selected by a Playwright project and files that import the
`test` function from `@playwright/test` are skipped. Importing only
`expect` or a type leaves the file subject to the rule. A Playwright
`testIgnore` pattern can therefore leave a spec without an owner.
A file that imports `test`, `it`, `describe`, `suite` or `bench` from `vitest`
is a Vitest test. It is always checked, even when a Playwright config cannot be
read or its `testDir` covers the file, because Playwright cannot run it.
Playwright matches string globs without regard to case at any depth below
`testDir`. A single star only matches within one path segment. An explicit
`projects: []` selects no specs. If an extended glob, a brace range such as
`{1..3}` in `testMatch` or `testIgnore`, or a dynamic setting could change
a finding, the check reports incomplete selection for that file. A computed
project list or a spread that might replace the list can make ownership
uncertain. A project's own `testIgnore` replaces the root value, so an
empty list can restore a spec excluded by the root.

## Valid example

```ts
// backend/api.test.ts
import { it } from 'vitest';

it('runs in the backend project', () => {});
```

```ts
// web/profile.test.ts
import { it } from 'vitest';

it('runs in the web project', () => {});
```

## Counterexample

`web/profile.test.ts` matches both `web/**/*.test.ts` and a broad
`**/*.test.ts` project.

```ts
// web/profile.test.ts
import { it } from 'vitest';

it('has two matching projects', () => {});
```

A config that is only partly read, such as `mergeConfig` with a base from
another package, makes the check `incomplete` instead of letting the rule pass on
projects it does not know. When the unread part can set `include`, `root` or
`projects`, a test that Vitest's default patterns match is not reported as unmapped,
because the config may own it, and it does not count as a second owner. An unread
`root` can be any folder, so this holds for a test in any folder. An `exclude` list
that a later statement changes proves no owner either.

## Limitations

Discovery skips any directory segment named `node_modules`, `dist`, `.git`,
`.next`, `coverage`, `fixtures`, `target`, or `build`. A test under one of
those names is not visible, so it is not reported as unmapped or multiply
mapped.

```text
src/build/users.test.ts
```

## Related rules

[`vitest-test-correspondence`](vitest-test-correspondence.md) checks source/test
pairing; [`vitest-ci-path-coverage`](vitest-ci-path-coverage.md) checks CI path
filters for the projects.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/vitest-project-mapping.md).
