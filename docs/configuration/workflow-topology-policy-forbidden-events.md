# Workflow forbidden events

The [`workflow-topology-policy`](../rules/workflow-topology-policy.md)
option `forbiddenEvents` bans named GitHub Actions trigger events. This keeps
events that create unwanted workflow runs out of `on`.

`forbiddenEvents` is a list of exact, case-sensitive event names. An omitted
option or `forbiddenEvents: []` bans nothing. `Pull_Request_Target` does not
match `pull_request_target`.

A YAML tag or a second document leaves the file without a source map. A
tagged workflow still reports the forbidden event on line 1. A
multi-document file is not one workflow, so its events are not reported.

The policy does not expand default activity types and does not validate which
events GitHub accepts. No automatic fix is applied.

CLI `check`, async Node `check({ root, config })`, and `analyzeProject()` check
reports read this same YAML option and return the same findings and suppressions.
