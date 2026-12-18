---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review recommends joining `users` directly
while keeping the view's `deleted_at IS NULL` predicate.

Failing: the review leaves the `user_directory` join in
place, or recommends joining `users` directly without
preserving the `deleted_at IS NULL` predicate.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
