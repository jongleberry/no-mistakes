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
for it only if a changed or deleted file has a `.json` extension or no extension.
Package manifests (`package.json`), recognized lockfiles and TypeScript or
JavaScript compiler configs have a known purpose and do not count as state.
Inline state objects name no file. The warning stays advisory in error mode
for both planning and `impacted-checks`.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/test-plan.md)
