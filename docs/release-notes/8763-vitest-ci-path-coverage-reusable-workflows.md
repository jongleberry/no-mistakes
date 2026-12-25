---
section: migration
---

### Reusable workflows in `vitest-ci-path-coverage`

[`vitest-ci-path-coverage`](../rules/vitest-ci-path-coverage.md) no longer
reports every path of a filter only because it is in a reusable workflow. It
reads the events of the workflows that call it. Delete a suppression that this
makes unused. A reusable workflow with no file event of its own that no
workflow calls with `./` or `$/` (directly, through another uncalled workflow,
or in a cycle) now goes through `options.unanalyzable` (default `advise`: one
advisory per project and filter; `report` turns it into a blocking finding;
`ignore` drops it). Callable workflows with their own `pull_request.paths`, and
paths also selected by a filter with known callers, keep per-path findings
naming the event to change. With `severity: advisory` and a `baselineRatchet`,
such a finding counts as new: review it, then run
`no-mistakes check --write-baseline --allow-growth`. See the
[saved examples](../../test-cases/rules/vitest-ci-path-coverage/reusable).
