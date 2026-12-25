---
section: breaking
---

### PostgreSQL findings in inserted SQL move to the line that inserts it

PostgreSQL rules now report text that a constant inserts into SQL on the line
that inserts it, not on lines counted down the file from there. A `check` that
passed can exit 1 after an upgrade without a new problem in the code:

- With a [`baselineRatchet`](../configuration/baseline-ratchet.md), a repository
  whose baseline holds findings in or after an inserted constant sees them as
  new, and the old entries as stale. Review the new findings, then run
  `no-mistakes check --write-baseline --allow-growth` and review the change to
  the baseline. Without `--allow-growth` the command removes the stale entries,
  keeps the new findings blocking and exits 1.
- A `no-mistakes-disable-next-line` or `no-mistakes-disable-line` comment placed
  at an old line no longer covers its finding. Move it, for every PostgreSQL
  rule. With `reportUnusedDisableDirectives: report`, a comment left behind is
  also flagged.

Locks in inserted text are also told apart where an earlier version could count
them as one or miss one, which can fail a `check` that passed. With
`maxUnmarked`, `postgres-lock-reason` counts each of two such locks, so correct
the ceiling or add the reasons. `postgres-lock-inventory` counts the lines of
the SQL, not of the file, between a reason comment and a lock or lock helper
call in such a query, so add a reason beside one that it now reports.

A baseline written by `no-mistakes postgres lock-inventory --write-baseline`
still matches.
