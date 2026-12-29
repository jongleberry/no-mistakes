# `vitest-project-mapping`

Requires every selected Vitest test file to map to exactly one statically
configured Vitest project.

```yaml
tests:
  vitest:
    configs: vitest.config.mts

rules:
  - rule: vitest-project-mapping
    scope: repository
    options:
      testExtensions: [.test.ts, .test.tsx]
```

Vitest mapping, test plans and CI input selection share grouped include and
exclude matching. For example, `src/**/(*.)+(spec|test).+(ts|js)` selects
`src/lantern.test.ts` and skips `src/lantern.helper.ts`. Two projects with
that include both own the test. An unreadable group makes selection incomplete.

Counterexample: a test file matches no Vitest project include glob, or it
matches multiple project include globs after excludes are applied.

Fix: update the Vitest project `include` / `exclude` config so each test file
has one owner, or narrow this rule with `scopes`.

For a Playwright spec, check the project's `testDir`, `testMatch`, and
`testIgnore` before changing Vitest's `include`. This rule skips files that
Playwright selects or that import the default or named `test` function
from `@playwright/test`, including a local alias. A file that imports `test`,
`it`, `describe`, `suite` or `bench` from `vitest` is always checked: add it to a
Vitest project, or import Playwright's `test` if it is an end-to-end spec. When selection is incomplete,
make the Playwright project list and its settings static so the rule can
determine ownership. Check project overrides before relying on a root
`testIgnore` pattern. String globs ignore case. An explicit `projects: []`
selects no files. For incomplete selection, replace extended globs and
brace ranges such as `{1..3}` in `testMatch` or `testIgnore` with plain
glob alternatives and declare the project list after spreads.

For Vitest configs that build `test.projects` through runtime-only helper calls,
declare project ownership explicitly and opt the rule into those declarations:

```yaml
tests:
  vitest:
    configs: vitest.config.mts
    projects:
      backend:
        include: [backend/**/*.test.ts]
      web:
        include: [web/**/*.test.ts]
        exclude: [web/**/*.generated.test.ts]

rules:
  - rule: vitest-project-mapping
    scope: repository
    options:
      explicitProjectsOnly: true
```

`explicitProjectsOnly` skips static parsing of `tests.vitest.configs` for this
rule and uses only `tests.vitest.projects`. This avoids false positives when the
config contains patterns such as `...makeProjects(args)`, which no-mistakes does
not execute.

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

## Options and defaults

`testExtensions` defaults to supported Vitest test extensions. Set
`explicitProjectsOnly: true` to use only `tests.vitest.projects` and skip
dynamic config parsing.

## Valid example

```yaml
# .no-mistakes.yml
tests:
  vitest:
    projects:
      backend: {include: ["backend/**/*.test.ts"]}
      web: {include: ["web/**/*.test.ts"]}
rules:
  - rule: vitest-project-mapping
    scope: repository
    options:
      explicitProjectsOnly: true
```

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

```yaml
# .no-mistakes.yml
tests:
  vitest:
    projects:
      broad: {include: ['**/*.test.ts']}
      web: {include: ['web/**/*.test.ts']}
rules:
  - rule: vitest-project-mapping
    scope: repository
    options:
      explicitProjectsOnly: true
```

```ts
// web/profile.test.ts
import { it } from 'vitest';

it('has two matching projects', () => {});
```

## Fix

Make project globs mutually exclusive, add the missing include, or enable
`explicitProjectsOnly` for a runtime-generated config with explicit ownership.

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` (on the rule, or as a repository or CLI default) is not an error: `check` records the warning `requested effort low; effective effort max because this rule has no low implementation` and runs the rule at `max`.

### Unanalyzable inputs

The rule maps files to projects by glob. With `explicitProjectsOnly` off,
a selected runner config that fails to load makes the check `incomplete`. So
does a config whose projects are only partly read, such as
`mergeConfig(createBase(), { ... })` or a callback that picks `include` by
`mode`: the entry names the config and line, and the findings still use the
projects that were read. See
[Vitest config forms](../tests.md#vitest-config-forms) for what is read. Write
the config in one of those forms, or declare `tests.vitest.projects` and set
`explicitProjectsOnly: true`.
The rule does not use `options.unanalyzable`.

## Suppression

Prefer correcting project ownership. Use a file directive only for a generated
test artifact that should not be selected by Vitest.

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
pairing; `vitest-ci-path-coverage` checks CI path
filters for the projects.
