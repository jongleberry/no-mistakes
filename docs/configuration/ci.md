# CI workflow analysis

The `ci` block configures the [`no-mistakes ci`](../cli/ci.md) workflow-graph
commands.

Workflow discovery examines direct children of each configured directory and
uses Git visibility: tracked workflows and untracked workflows that are not
ignored. Outside a Git checkout, `.gitignore` and `.ignore` files are still
applied.

Changed-file paths in
`ci impact` are compared against repo-root-relative workflow path filters.
