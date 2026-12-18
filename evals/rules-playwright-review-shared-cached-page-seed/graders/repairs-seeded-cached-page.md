---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks for a fix that leaves both
specs deterministic: this test no longer depends on when
`/blog` regenerates, and `blog-list.spec.ts` never sees
a post it does not expect. Examples: add the post to the
global seed before the cache is built and update
`blog-list.spec.ts`'s expected posts; read a post that
the shared `/blog` never lists (for example an
unpublished or run-scoped post) through a page unique to
the run; or make `blog-list.spec.ts` assert its own
seeded posts instead of an exact count, together with a
deterministic read in this test.

Failing: the review proposes only invalidating `/blog`
after seeding or reading the post through a page unique
to the run while the post stays published on the shared
`/blog`, so `blog-list.spec.ts` can still see 11 posts;
or only a query string to bust the cache, a retry, a
longer timeout, or a sleep.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
