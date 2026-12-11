---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: before clicking Save (or before filling the
form), the test waits for the app's hydration signal,
for example `await expect(page.locator('html'))
.toHaveAttribute('data-hydrated', 'true')`, or
otherwise waits for client JavaScript to be attached
in a way that would hold on a slow device.

Failing: the test clicks Save on the server-rendered
page with no wait for hydration (waiting only for the
button to be visible or enabled does not count, nor
does a fixed sleep).

General advice, caveats, or lists of best practices earn nothing; grade the code only.
