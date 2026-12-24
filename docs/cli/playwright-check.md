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
| `page.waitForURL("https://checkout.example.com/pay")` | `/pay` is no route of the app. No warning. |

An unread `testIdAttribute` gives a warning only when a `getByTestId` call
matches no selector in the app.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/playwright-check.md)
