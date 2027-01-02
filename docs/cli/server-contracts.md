# `no-mistakes server contracts`

Comparing client route references with server declarations exposes mismatches
between requested and available endpoints.

SvelteKit and Astro client references include matching requests without
query strings. For example, both `fetch("/opt/x")` and `fetch("/opt/en/x")`
match the SvelteKit endpoint `opt/[[lang]]/x/+server.ts`. The analyzer does
not infer missing query keys from these filesystem registrations.

Route warnings in `diagnostics` explain gaps in the inventory. For example,
an unknown Express mount prefix can hide a handler even when the client
requests its URL. These warnings leave the exit status unchanged.

For NestJS handlers, a named `@Query("key")` from `@nestjs/common` declares
a query parameter, including when the import is aliased. A whole-object
`@Query()` supplies no static keys.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-contracts.md)

A named Hono middleware can require a query parameter before the last handler
runs. The report counts keys read by a local `createMiddleware` callback on
each route that passes it as a handler.
A guard such as `if (!c.req.query("area"))` also counts as a read.

`server contracts` compares native `fetch` calls only. It does not read
configured HTTP client helpers (`tests.playwright.httpClientHelpers`) or emit
their unresolved-URL warnings.
