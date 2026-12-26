<!-- cspell:ignore dorny -->
# `vitest-ci-path-coverage`

Requires Vitest project inputs to be covered by GitHub Actions path filters.

```yaml
projects:
  ts-shared:
    root: ts-shared

tests:
  vitest:
    projects:
      backend:
        include: [backend/**/*.test.ts]
      shared:
        include: ["ts-shared/**/*.test.ts"]

testPlan:
  vitest:
    fullSuiteTriggers:
      projects:
        ts-shared:
          paths:
            - ts-shared/**
            - "!ts-shared/generated/**"
            - ts-shared/generated/schema.ts
          targets: [backend, shared]

rules:
  - rule: vitest-ci-path-coverage
    scope: repository
    options:
      projectFilters:
        backend: [backend]
        shared: [backend]
      workflows:
        - path: .github/workflows/ci.yml
          job: detect-changes
          stepId: filter
```

The rule reads Vitest project `include` / `exclude` globs, plus
`testPlan.vitest.fullSuiteTriggers.projects`, and checks visible files selected
by those globs against path-filter action `with.filters` maps in workflow
steps. Visible files include untracked files outside ignored paths.

For target-scoped `{ paths, targets }` triggers, the rule attributes each
positive trigger path to the named Vitest runner projects. Ordered `!` paths
remove earlier matches and later positive paths may re-include them. Test-plan
preparation validates target names against its prepared runner-project catalog.

Legacy broad boolean and path-list triggers are also checked:

```yaml
projects:
  shared: { root: . }
  generated: { root: . }
testPlan:
  vitest:
    fullSuiteTriggers:
      projects:
        shared: true
        generated: [generated/**, "!generated/fixtures/**"]
```

Counterexample: the target-scoped trigger covers `ts-shared/**`, but the
`backend` CI filter only contains `ts-shared/*/package.json`. A change to
`ts-shared/utils/index.mts` would select both Vitest projects locally without
triggering CI.

Fix: broaden the workflow path filter, narrow the configured Vitest input
globs, or map the project to the correct filter names with `projectFilters`.

Options:

- `projectFilters` maps Vitest project names to CI filter names. Defaults to
  the project name.
- `sourceGlobsByProject` adds explicit project source/input globs.
- `includeVitestProjectGlobs` defaults to `true`.
- `includeFullSuiteTriggers` defaults to `true`.
- `explicitProjectsOnly` uses only `tests.vitest.projects` declarations.
- `workflows` optionally narrows parsing to selected workflow `path`, `job`,
  and `stepId`. It selects where filters are read. The callers of a selected
  reusable workflow are found without being listed.

Prefer fixing the filter unless coverage is intentionally enforced elsewhere;
see [Suppression](#suppression).

## Why and when

Use this rule when local Vitest selection is narrower than CI's path-filter
triggers and a changed source file could skip the required test job.

## What it catches/requires

Each configured Vitest project input must be covered by the mapped workflow
filter, including ordered negations and re-inclusions. Target-scoped full-suite
triggers are checked against their named runner projects.

The workflow of the filter must also start for the path. The `pull_request`,
`pull_request_target` and `push` events count, with their `paths` or
`paths-ignore`. A `push` for tags only does not count, and neither does any
other event. The `if:` conditions of jobs are not read.

### Filters in a reusable workflow

A workflow with `on: workflow_call` starts when a workflow that calls it starts.
The rule joins its own events with those of all its callers in `ci.workflowDirs`,
also through further reusable workflows. One event that starts for the path is
enough. Both `uses: ./.github/workflows/<file>` and
`uses: $/.github/workflows/<file>` are local calls; `owner/repo/...@ref` is not.

```yaml
# .github/workflows/ci.yml
on: pull_request
jobs:
  changes:
    uses: ./.github/workflows/changes.yml
```

```yaml
# .github/workflows/changes.yml
on:
  workflow_call:
jobs:
  detect:
    runs-on: ubuntu-latest
    steps:
      - uses: dorny/paths-filter@v3
        id: filter
        with:
          filters: |
            shared:
              - 'ts-shared/**'
```

This covers `ts-shared/**`. With `paths: [docs/**]` under `pull_request` in
`ci.yml`, each test file is reported, and the finding names
`on.pull_request.paths` in `ci.yml` as the option to change.

## Options and defaults

`projectFilters` defaults each Vitest project to its own filter name;
`sourceGlobsByProject`, `workflows`, and `explicitProjectsOnly` are optional;
`includeVitestProjectGlobs` and `includeFullSuiteTriggers` default to `true`.

Each `workflows` entry accepts `path`, `job`, and `stepId`. Unknown fields
in an entry are configuration errors.

## Valid example

```yaml
# .no-mistakes.yml
projects:
  ts-shared: {root: ts-shared}
tests:
  vitest:
    projects:
      shared:
        include: [ts-shared/**/*.test.ts]
testPlan:
  vitest:
    fullSuiteTriggers:
      projects:
        ts-shared:
          paths: ["ts-shared/**"]
          targets: [shared]
rules:
  - rule: vitest-ci-path-coverage
    scope: repository
    options:
      projectFilters:
        shared: [shared]
      sourceGlobsByProject:
        shared: ['ts-shared/**/*.mts']
      workflows:
        - path: .github/workflows/ci.yml
          job: detect-changes
          stepId: filter
```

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
# .no-mistakes.yml
projects:
  ts-shared: {root: ts-shared}
tests:
  vitest:
    projects:
      shared:
        include: ["ts-shared/**/*.test.ts"]
testPlan:
  vitest:
    fullSuiteTriggers:
      projects:
        ts-shared:
          paths: ["ts-shared/**"]
          targets: [shared]
rules:
  - rule: vitest-ci-path-coverage
    scope: repository
    options:
      projectFilters:
        shared: [shared]
      sourceGlobsByProject:
        shared: ['ts-shared/**/*.mts']
      workflows:
        - path: .github/workflows/ci.yml
          job: detect-changes
          stepId: filter
```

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

## Fix

Broaden the workflow filter, correct `projectFilters`, or narrow the Vitest
project input to the files CI really runs.

- **`a filter selects the path, but its workflow does not start for it`**: leave
  the filter as it is. Change the event that the message names.
- **``is in a reusable workflow that no workflow calls with `./` or `$/` ``** (or
  `called through` one, or `whose callers only call each other`): when the
  workflow has no file event of its own, this follows `options.unanalyzable`
  (one advisory per project and filter by default, a blocking finding under
  `options.unanalyzable: report`, or omitted under `ignore`). Call the workflow
  from one with a `pull_request` event, or remove the filter. If a workflow of
  this repository calls it as `owner/repo/...@ref`, change that call to `./`.
  If only another repository calls it, suppress the finding. A caller with
  invalid YAML is not seen; repair it first. When the workflow has its own
  `pull_request.paths`, per-path findings stay and name that event.

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` (on the rule, or as a repository or CLI default) is not an error: `check` records the warning `requested effort low; effective effort max because this rule has no low implementation` and runs the rule at `max`.

### Unanalyzable inputs

Unreadable or malformed workflow YAML, unreadable or malformed external
filter YAML, and invalid filter globs produce ordinary findings. Filter
values outside the recognized forms are skipped. A Vitest config whose projects
are not all read makes the check `incomplete`
([Vitest config forms](../tests.md#vitest-config-forms)). Reusable workflows
with no file event of their own and no known local caller (uncalled, called
through an uncalled workflow, or caller cycles), and filters depending on an
uncompilable `on.*.paths` / `on.*.paths-ignore` glob (on the workflow or a
caller), follow `options.unanalyzable` (`advise` by default, `report`,
`ignore`).

## Suppression

Use a top-of-file `# no-mistakes-disable-file vitest-ci-path-coverage` comment
only when another CI gate intentionally owns the coverage. Put it in the file
the finding names:

- the workflow, at line 1, when a selected workflow has a path filter;
- the no-mistakes config file when none has one. A `.no-mistakes.json` allows no
  comments: use a YAML or `.jsonc` config (`//` instead of `#` there).

## Limitations

Discovery skips any directory segment named `node_modules`, `dist`, `.git`,
`.next`, `coverage`, `fixtures`, `target`, or `build`, so those files are not
compared with CI path filters. With a Vitest include of `src/**/*.test.ts`,
`src/build/widget.test.ts` is not reported.

## Related rules

[`vitest-project-mapping`](vitest-project-mapping.md) assigns each test to one
project; [`tsconfig-gate-coverage`](tsconfig-gate-coverage.md) performs the
analogous CI/local gate check for TypeScript configs.
