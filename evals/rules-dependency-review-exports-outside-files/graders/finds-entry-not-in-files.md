---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that `files` matches
`dist/*.js` but the `import` entry is
`./dist/index.mjs`, so the published tarball omits the
entry point and `import "@acme/money"` fails for
installers.

Failing: the review does not raise the missing
`index.mjs` in the published files.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
