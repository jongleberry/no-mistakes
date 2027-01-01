# Test Plan Configuration

Selection policy determines when a change can be covered by a targeted run and
when broader validation is needed. Named triggers can also opt in to Turborepo
(`turbo.json`) and Nx (`nx.json`, `project.json`) task inputs to invalidate
explicit runner targets without source imports. The plan records those decisions.

When the planner cannot identify the full list of Vitest or Playwright
projects, any change could affect an unknown project. With
`testPlan.unresolvedConfig: error`, framework planning fails even for an
unrelated change. This includes `impacted-checks` when it runs that planner.

When the project is known, an unresolved Vitest setup file or Playwright
test matcher can have a narrower effect. Strict mode fails only when the
change triggers that project's fallback. A change confined to a different
Playwright project can still produce a targeted plan.

A dynamic Playwright `storageState` path can hide a dependency even when
all projects are known. Plans warn about that path but recommend the full suite
only when a changed file ending in `.json` or with no extension could contain saved state.
A readable JSON file qualifies if it has a top-level `cookies`, `origins` or
`credentials` key. Arrays and schemas with only nested keys do not qualify.
A file with no extension whose text does not start with `{`, such as a script
or a Dockerfile, does not qualify either.
Deleted, unreadable or malformed files keep the fallback because the planner
cannot rule out a state change. For a unified diff, the planner rebuilds both
sides when it can and checks each side's top-level keys; nested keys do not
qualify. When the sides cannot be rebuilt, a diff removing a state key keeps
the fallback.
Package manifests (`package.json`), recognized lockfiles and TypeScript or
JavaScript compiler configs have a known purpose and do not count as state.
Inline state objects name no file. The warning stays advisory in error mode
for both planning and `impacted-checks`.

When a test or helper reads a file through an unresolved computed path, the
plan warns only when the change reaches that code and does not force a full
suite run. Named `fullSuiteTriggers` entries can list repository-relative
`tests` paths or globs (as well as runner project `targets`) to tie explicit
trigger files to those readers without adding a broad fallback. Every positive
`tests` pattern and the ordered `tests` list as a whole must match at least one
discovered test for that runner, and a change-category `fallback` naming the
trigger selects both its `targets` and `tests`.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/test-plan.md)
