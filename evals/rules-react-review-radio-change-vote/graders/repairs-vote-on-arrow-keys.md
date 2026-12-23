---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to cast the vote from a separate
button or form submit, to use buttons instead of radios, or
to make arrows only move focus and Space select.

Failing: the fix still votes from the change event (for
example only debouncing it or disabling the radios), or
there is none.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
