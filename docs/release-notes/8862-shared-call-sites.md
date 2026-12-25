---
section: migration
---

### `fetches` lists each shared call once for each side

[`fetches`](../cli/fetches.md) lists each call site once for each side it runs on,
however many imported modules lead to it. A `"use client"` component or a
`"use server"` action runs on one side, so a page and a client component that
both import it list that call once. A module with no directive runs on the side
that imports it. When both a page and a client component import that file, the
call stays listed twice, once for each side. Two calls written in source stay
two, including two calls to the same path. A cycle lists each file once. The
order in which routes are analyzed does not change the list. `fetches` drops
the other repeated copies, so `totalApiCalls` and `duplicateApiCalls` can be
lower, and, like the Playwright coverage, it gains calls that the order of the
routes had dropped. That coverage uses the same walk, so `coveredFetchApis` and
fetch edges can grow by those recovered calls. `uncoveredFetchApis` can grow
when a recovered call has no test, and it can fall when that call is one a test
already reaches. No rule exit code reads these lists. The JSON fields stay the
same.
