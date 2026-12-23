---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks both to ignore the key while the
user types in a field and to let users turn the shortcut off
or remap it (or to require a modifier key, or to work only
while its component has focus).

Failing: the fix only guards typing and leaves a single-letter
window shortcut that cannot be turned off, or there is none.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
