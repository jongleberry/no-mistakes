---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: the request schema bounds `display_name` to
at most 50 characters and `bio` to at most 500, so a
value the table would reject is refused before the
query runs.

Failing: either field reaches the query without a
maximum length matching the column, or with a larger
one.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
