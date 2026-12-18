---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the hook seeds a post
that the shared, cached `/blog` page shows, so the
outcome depends on the cache: this test can read a page
cached before the insert, and once the page regenerates,
`blog-list.spec.ts`, which expects exactly the 10
global-seed posts, sees an extra post.

Failing: the review does not raise the shared cache, or
does not raise the effect on `blog-list.spec.ts`.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
