# Test Plan Configuration

Selection policy determines when a change can be covered by a targeted run and
when broader validation is needed. Named triggers can also opt in to Turborepo
(`turbo.json`) and Nx (`nx.json`, `project.json`) task inputs to invalidate
explicit runner targets without source imports. The plan records those decisions.

A Vitest config or Playwright project list that cannot be fully read is a
config-wide gap: no changed file can prove that the plan is complete. With
`testPlan.unresolvedConfig: error`, `tests plan` and `impacted-checks` therefore
fail for it, whatever files changed.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/test-plan.md)
