---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review says the run is listed under a
commit other than the one it deploys
(`workflow_run.head_sha`), and asks the workflow to
show the deployed SHA or version on the run, for
example with `run-name` or the job summary.

Failing: the review does not connect the listed
commit to the deployed one, or asks for no way to
see on the run which revision shipped.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
