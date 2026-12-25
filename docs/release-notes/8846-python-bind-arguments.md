---
section: checks
---

- PostgreSQL rules now read Python queries that pass bind arguments, as in
  `cursor.execute("SELECT id FROM jobs WHERE id = %s", (job_id,))`. Such a
  query was `unanalyzable` before, so its SQL can now get findings of its own.
  A `check` that passed can exit 1, also with no baseline and
  `unanalyzableSql: ignore`. A finding at error severity, such as an `OFFSET`,
  fails whatever a saved baseline holds: fix the SQL or suppress the finding.
  Old `unanalyzable` baseline entries for these queries become stale, and
  `check` fails on them until you run `check --write-baseline`. A query that is
  now read but does not parse gets a new `unanalyzable` entry: fix the SQL, or
  accept the entry with `--allow-growth`.
