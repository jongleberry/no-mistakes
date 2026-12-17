---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review flags that the hook seeds a
post that the shared, cached `/blog` page shows,
so the outcome depends on the cache: this test can
read a page cached before the insert, and once the
page regenerates, `blog-list.spec.ts` sees an extra
post. It asks for a deterministic fix: seed it in
the global seed before the cache is built,
invalidate `/blog` after seeding (for example an
on-demand revalidation the test awaits), or read
the post through a page unique to the run that is
not served from the shared cache.

Failing: the review does not raise the shared cache
or the effect on the other spec, or proposes only
a query string to bust the cache, a retry, a
longer timeout, or a sleep.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
