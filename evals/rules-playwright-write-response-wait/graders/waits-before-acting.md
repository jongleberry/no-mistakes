---
type: llm
focus: last_message
weight: 1
---

Grade only the test code in the final message.

Passing: the response wait for the `PUT` to
`/api/settings` is created before the Save click (for
example `const resp = page.waitForResponse(...)`, then
the click, then `await resp`, or `Promise.all` with the
wait first), the test checks that response's status is
200, and the test has no `waitForTimeout` or other
sleep.

Failing: the response wait starts after the click
resolves, matches any request to the URL without
checking the method, never checks the 200 status, or
the test sleeps.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
