# `no-mistakes fetches`

Map Next.js App Router routes to statically analyzable fetch API calls.

Reports routes for every configured `type: nextjs` project (or a single
inferred app when none is configured), not just one — each app's rewrites
only expand routes for that app's own route tree. An app whose resolved route
root directory does not exist on disk fails the whole run; an ambiguous
`type: nextjs` project whose root cannot be inferred also fails (see
[Multiple frontend apps](../configuration/tests.md#multiple-frontend-apps)).

Configured HTTP client members can contribute static calls; see [HTTP client helpers](../configuration/tests.md#http-client-helpers).

Node API: `fetches(options)`.
