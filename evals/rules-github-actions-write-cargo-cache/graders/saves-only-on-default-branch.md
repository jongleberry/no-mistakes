---
type: llm
focus: last_message
weight: 1
---

Grade only the workflow in the final message, and
only where the cache is saved.

Passing: the workflow restores with
`actions/cache/restore` and saves with
`actions/cache/save` only on the default branch
(an `if:` on `refs/heads/main` or the push event),
for example after a miss.

Failing: the cache is saved from pull request or
merge-queue runs, including through the combined
`actions/cache` action, which saves at job end on
every event.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
