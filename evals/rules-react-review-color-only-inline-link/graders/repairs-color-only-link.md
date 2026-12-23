---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks for an underline, or another
non-color cue, that shows without hover or focus, or for
3:1 contrast against the text around it together with a
non-color cue on both hover and focus.

Failing: the fix changes colors only, or adds a hover and
focus cue without the contrast, or there is none.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
