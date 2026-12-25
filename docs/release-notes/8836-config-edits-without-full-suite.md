---
section: test-plans
---

### Two config edits no longer select the full suite

With `globalConfigFallback: true`, two edits to the no-mistakes config no longer
select the full suite: one to a `test-no-unmocked-dynamic-imports` entry, and one
to a project that only this rule names. The rule chooses which tests `check`
reads, not which tests a runner runs. An edit to `tests.vitest` or
`tests.playwright` still selects the full suite of its own framework.
