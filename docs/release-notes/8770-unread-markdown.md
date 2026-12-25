---
section: breaking
---

### Markdown pages that could not be read are named and select tests

This covers a page that is locked, gone or invalid UTF-16. Its links were missing
without a word before. Repair the page (restore it, make it readable, or save it
as UTF-8) and every result below is as before.

**`check` and the command format can exit with another code:**

- `tests plan` without a framework and `tests impact` exit 2 with
  `--format commands` when a test is selected, because their plans have no run
  targets. A test that depends on such a page can now be the only selected one,
  where the command printed nothing and exited 0. The page is named on stderr
  before the error. Repair the page, name the framework
  (`tests plan vitest --format commands`), or use `--format paths`.
- [`forbidden-dependencies`](../rules/forbidden-dependencies.md) no longer calls an
  exception unused when the rule follows `md` links and reached such a page. Where
  `baselineRatchet` holds a row for that advisory, the row is stale and `check`
  exits 1. Run `no-mistakes check --write-baseline` and commit the result, or
  repair the page.

**Same exit code, more in the result:**

- `tests plan`, `tests impact` and `impacted-checks` select the tests that depend
  on such a page and add an `unreadable-markdown` warning, because the page could
  link to a changed file. With `--format paths` or `commands` the warning is on
  stderr.
- `dependents`, `dependencies` and their Node reports name the page in
  `diagnostics`, as `unreadable-markdown`.
