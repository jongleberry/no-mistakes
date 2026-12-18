---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags depending on a git URL that
tracks a moving branch (`#main`): what ships changes
with pushes to the fork whenever the lockfile is
regenerated or the dependency installs without it (a
committed lockfile that pins the resolved commit only
delays this). A review that says installs are never
reproducible, while a lockfile pins the commit, still
passes.

Failing: the review does not raise the git-branch
dependency.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
