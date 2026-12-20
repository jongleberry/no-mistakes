---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that a too-long `headline`
or `handle` from the request reaches PostgreSQL, fails
a constraint (the `articles_headline_len` check or the
`varchar(60)` length), and comes back as a 500, or with
the database's raw error message, instead of a client
error.

Failing: the review does not raise that request input
can trip these constraints and surface as a 500 or a
raw driver message.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
