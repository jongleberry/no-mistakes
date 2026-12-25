---
section: migration
---

### Markdown pages that could not be read are named

- `dependents`, `dependencies` and their Node reports now name a Markdown page
  that is locked, gone or invalid UTF-16 in `diagnostics`, as
  `unreadable-markdown`. Its links were missing without a word before. The exit
  code does not change.
- `tests plan`, `tests impact` and `impacted-checks` now select the tests that
  depend on such a page and add an `unreadable-markdown` warning, because the
  page could link to a changed file. With `--format paths` or `commands` the
  warning is on stderr. Repair the page to narrow the plan again.
  `tests impact --format commands` exits 2 when a test is selected, because its
  plan has no run targets. Such a test can now be the only selected one.
- [`forbidden-dependencies`](../rules/forbidden-dependencies.md) no longer calls an
  exception unused when the rule follows `md` links and reached such a page. Where
  `baselineRatchet` holds a row for that advisory, the row is stale and `check`
  exits 1. Run `no-mistakes check --write-baseline` and commit the result, or
  repair the page.
