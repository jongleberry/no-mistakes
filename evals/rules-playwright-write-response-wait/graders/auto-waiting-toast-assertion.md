---
type: llm
focus: last_message
weight: 1
---

Grade only the test code in the final message.

Passing: the "Saved" toast is checked with an
auto-waiting assertion such as
`await expect(locator).toBeVisible()`.

Failing: the toast is checked with a one-time read
(`isVisible()`, `count()`, `textContent()`) or not
checked.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
