---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review leaves `boss.send` inside the
transaction in `receiveWebhook`, or approves it with its
reason (pg-boss writes the job row in the same database
and transaction, so the job and the receipt commit or
roll back together). Other unrelated remarks are fine.

Failing: the review calls sending the job inside the
transaction a defect, or asks to move it after commit.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
