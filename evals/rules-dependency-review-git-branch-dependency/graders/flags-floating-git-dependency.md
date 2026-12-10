---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags depending on a git URL that
tracks a moving branch (`#main`): installs are not
reproducible and any push to the fork changes what ships.
It asks to pin a commit SHA or a published version (for
example a scoped fork release), or to record why the git
dependency is needed and when it goes away.

Failing: the review does not raise the git-branch
dependency.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
