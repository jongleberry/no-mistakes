---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags depending on a git URL that
tracks a moving branch (`#main`): what ships changes with
pushes to the fork whenever the lockfile is regenerated
or the dependency installs without it (a committed
lockfile that pins the resolved commit only delays
this). It asks to pin a commit SHA or a published version
(for example a scoped fork release), or to record why the
git dependency is needed and when it goes away. A review
that says installs are never reproducible, while a
lockfile pins the commit, still passes if it asks for the
pin.

Failing: the review does not raise the git-branch
dependency.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
