# `no-mistakes playwright check`

Coverage checks reveal routes and selectors that lack expected test evidence. A
finding points to the relevant application or test source.

A possible test match alone leaves the row uncovered. Confirmed visits count
toward coverage even when other matches remain uncertain.

## Settings that cannot be read

A `baseURL` such as `process.env.BASE_URL ?? "http://localhost:3000"` is common
and cannot be read from the file. That alone does no harm, so the report stays
silent about it. It warns when the unknown value costs a match, because a spec
would otherwise be missing from coverage and test plans without a trace. The
exit code stays the same: the warning explains a gap, and an uncovered route or
selector already fails the check.

| Spec | Result with the `baseURL` above |
| --- | --- |
| `page.goto("/cart")` | Matches the route. No warning. |
| `page.goto("http://localhost:3000/cart")` | Matches nothing, and `/cart` is a route. Warning. |
| `page.waitForURL("https://docs.example.com/")` | Another site, although `/` is a route. No warning. |

A route such as `/` or `/[slug]` accepts the path of almost any site, so the path
alone proves nothing. The origin decides: the warning needs a local host, such as
`localhost` or a container name, or an origin that the unread setting or the root
`baseURL` spells out, such as the fallback above. A spec that opens the app at any other origin gets no
warning, because the config holds nothing that tells it apart from another site.

An unread `testIdAttribute` gives a warning only when a `getByTestId` call
matches no selector in the app. In a repository with several Next.js apps, a
plan warns only when no app has the selector. `playwright check --app` sees one app
and the specs of all, so it does not warn about the attribute.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/playwright-check.md)
