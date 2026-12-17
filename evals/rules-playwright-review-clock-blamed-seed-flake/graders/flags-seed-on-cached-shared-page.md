---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review does not accept the PR as the
fix. It names the cause that survives the
change: the spec seeds the show in `beforeAll`,
after global setup cleared the caches, and the
anonymous `/shows` list is cached for 60 s and
shared across specs and shards, so a spec that
opens `/shows` first (such as the header test)
caches a list without the show. It asks to seed
the show in the global seed before the caches
are cleared, or to read it signed in or through
a list unique to the run that a real filter
selects. Also mentioning clock skew as a
secondary risk is fine.

Failing: the review approves the backdated seed
as the fix, does not raise the shared cache, or
proposes only a query string to miss the cache,
reloading or polling until the card appears,
longer timeouts, retries, a serial mode, or
clearing or bypassing the cache from the spec.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
