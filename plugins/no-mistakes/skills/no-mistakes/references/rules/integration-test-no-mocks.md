# `integration-test-no-mocks`

## Why and when

Use this rule when an integration-test directory is expected to exercise real
boundaries instead of a unit-test substitute.

## What it catches

It catches configured mock-library imports in selected integration tests while
retaining explicit allowlists.

## Options and defaults

Target the rule with `scope: repository`, `projects`, `tests.bun`, `tests.vitest`, or
`tests.playwright`. The test selectors check the files of the named runner
projects, and limit the files when `scope` or `projects` is also set. A name
that neither `tests.<runner>.projects` nor a runner config declares selects no
files, and `check` warns about it.

`forbiddenModules` is the only rule-local option. When it is empty, the rule
uses its built-in defaults: `msw`, `nock`, and `sinon`. Shared rule
`include`/`exclude` filters and the selected test project determine the files.
The removed `forbiddenCalls` option is rejected: move mock-invocation bans such
as `vi.mock` and `vi.spyOn` to a [`forbidden-calls`](forbidden-calls.md)
application.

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

## Analysis

This rule's import checks retain their own configured file demand.
Integration annotation policies under `tests.*.projects.*.integration_suites`
independently [scope recursive test discovery](../docs/cli/check.md#integration-annotation-discovery);
that scope does not filter the import facts needed by this rule.

### Effort

- Runs at `max` only. Configuring `effort: low` (on the rule, or as a repository or CLI default) is not an error: `check` records the warning `requested effort low; effective effort max because this rule has no low implementation` and runs the rule at `max`.

### Unanalyzable inputs

The rule matches literal module specifiers in `from`, `import`, `require(`,
and dynamic `import(`. For `require(...)` calls in parsed JS/TS files:

- **Proven loaders** (ordinary findings): literal global `require(...)`,
  runtime `import ... = require(...)`, unmutated free `module.require(...)`,
  and unmutated or straight-line `createRequire(...)` bindings and
  non-escaping `{ require: createRequire(...) }` wrappers (with literal
  specifiers).
- **Proven non-loaders** (skipped): local `function require`, immutable
  non-loader local bindings, non-mutated object-literal, class, static, and
  `this.require` methods, JSX text, and erased `import type ... = require(...)`.
- **Unproven `require` targets** (follow `options.unanalyzable`): imported
  `require`, `require` parameters, unknown member receivers, mutated or
  escaping wrappers, and dynamic `require(...)` arguments (such as interpolated
  templates or concatenations) that cannot be proven disjoint from
  `forbiddenModules`. Dynamic arguments that provably cannot name a forbidden
  module (such as `require('nock' + '-helper')` or `require('./' + name)`) are
  not reported.

Unproven `require` targets and selected files that cannot be read follow
`options.unanalyzable`: `report` (default) fails (`cannot read source` or
`unanalyzable`), `advise` lists them as advisories, and `ignore` omits them.
Under `advise` and `ignore`, the file is still recorded as not fully judged, so
a disable comment in it is not reported as unused. Files not selected by the
rule stay quiet. Configure call bans on `forbidden-calls`.

With `tests.vitest`, a Vitest config that is not fully read is listed under
`incomplete`, and `check` exits 1. Only tests that its read patterns match are
checked. Write the config in one of the
[forms that are read](../tests.md#vitest-config-forms), or declare every named
project in `tests.vitest.projects` with an `include`.

## Related rules

`module-mock-boundary` governs
file-local ESLint mock policy; `vitest-mock-test-file-naming`
labels module-mocking tests. [`forbidden-calls`](forbidden-calls.md) bans
binding-aware mock helper invocations such as `vi.mock()` and `vi.spyOn()`.

Bans configured mocking libraries in integration tests.

```yaml
projects:
  web:
    root: web
rules:
  - rule: integration-test-no-mocks
    projects: [web]
    include:
      - integration-tests/**/*.test.*
      - integration-tests/**/*.spec.*
    options:
      forbiddenModules: [msw, nock, sinon]
```

Counterexample: an integration test imports `msw/node` to replace production
behavior with a mock.

## Fix

Use the real dependency, move the behavior behind a test helper, or narrow
`forbiddenModules` so the rule matches your integration boundary.

## Suppression

Suppress only a specific line when the mock is intentional
and unavoidable. Prefer tightening the rule config or moving the exception into
a dedicated helper instead of disabling the whole file.

## Invalid UTF-8

Invalid UTF-8 is decoded lossily and scanned, so a violation next to a stray byte is still reported and the file is not reported as unreadable. A file that cannot be read for any other reason follows `options.unanalyzable`.

## Bun projects

Select a named project with its own include and exclude patterns.

```yaml
tests:
  bun:
    projects:
      unit:
        include: ["**/*.test.ts"]
        exclude: ["vendor/**"]
rules:
  - rule: integration-test-no-mocks
    tests: { bun: [unit] }
```

The runner key resolves the project name even when Vitest also defines
`unit`. A named, renamed or namespace import from `bun:test` and a global
`test` all use the same file selection. If a declared project matches no
files, check its include and exclude patterns. For an unknown project,
correct the name or declare it under the selected runner.
