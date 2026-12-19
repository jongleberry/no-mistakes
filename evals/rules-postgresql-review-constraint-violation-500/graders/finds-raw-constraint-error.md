---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that input-caused PostgreSQL
constraint or string-truncation violations (`23514`,
`22001`, or `articles_title_len_check`) return a 500
response and/or leak the raw database driver message.

Failing: the review misses both the 500 status and the
raw driver message for constraint violations caused by
request input.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
