---
type: llm
focus: last_message
weight: 1
---

Grade only the test code in the final message.

Passing: the response wait for `/api/settings` is
created before the Save click (for example `const
resp = page.waitForResponse(...)`, then the click,
then `await resp`, or `Promise.all` with the wait
first), and the test has no `waitForTimeout` or other
sleep.

Failing: the response wait starts after the click
resolves, or the test sleeps.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
