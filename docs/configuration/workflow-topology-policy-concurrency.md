# Workflow topology concurrency options

This page documents the `concurrencyPolicy`, `forbidConcurrencyGroupCollisions`,
and `forbidReusableWorkflowConcurrency` options of the
[`workflow-topology-policy` rule](../rules/workflow-topology-policy.md).

## `concurrencyPolicy`

Checked only when the map is non-empty. Every workflow or job whose
`concurrency` is present needs a row, and every row needs an owner that still
has a lock.
An empty map checks nothing. An owner id is a workflow path or a job id
`<path>#<key>`; quote job ids in YAML because `#` starts a comment.

| Field | Values | Meaning |
| --- | --- | --- |
| `pending` | `coalesce-latest`, `fifo` | `queue: max` is `fifo`. Any other queue, including the default, is `coalesce-latest`. |
| `cancellation` | `cancel-running`, `retain-running`, `conditional` | `cancel-in-progress: true` is `cancel-running`, `false` is `retain-running`, and an expression string is `conditional`. |
| `scope` | non-empty list | `pull-request`, `ref`, `sha`, `run`, `event`, `input-resource`, `fixed-resource`. |

Unknown names, a missing field, an empty `scope`, a duplicate scope entry, or
`fixed-resource` combined with another scope is a config error:
`workflow-topology-policy option concurrencyPolicy: ...`.

`cancel-in-progress` expressions must be one complete `${{ ... }}` value after
trimming. Anything else, such as `github.ref == main`, reports
`conditional cancel-in-progress expression invalid: <id>: <value>`.

Scope is read from `concurrency.effective.group`. Each `github.*` or `inputs.*`
reference is classified below. References are de-duplicated and ordered
`pull-request`, `ref`, `sha`, `run`, `event`, `input-resource`.
`github.workflow` and `github.run_attempt` are ignored. `fixed-resource` means
the group has no `github.*` or `inputs.*` reference. Any other reference is
`unsupported:<reference>` and cannot match a declared scope.

| Scope | References |
| --- | --- |
| `pull-request` | `github.event.pull_request.number`, `github.event.workflow_run.pull_requests` |
| `sha` | `github.sha`, `github.event.pull_request.head.sha`, `github.event.workflow_run.head_sha` |
| `ref` | `github.ref`, `github.ref_name`, `github.event.workflow_run.head_branch` |
| `run` | `github.run_id` |
| `input-resource` | `inputs.*`, `github.event.inputs`, `github.event.inputs.*` |
| `event` | `github.event_name`, `github.event.action`, `github.event.label.name`, `github.event.issue.number`, `github.event.schedule`, `github.event.workflow_run.event`, `github.event.workflow_run.id`, `github.event.workflow_run.workflow_id` |

The most specific table entry wins, so
`github.event.workflow_run.head_branch` is `ref` and
`github.event.workflow_run.head_sha` is `sha`. A reference the table does not
list, such as `github.actor`, is reported rather than guessed.

## `forbidConcurrencyGroupCollisions`

`false` by default, which reports nothing. `true` reports every set of two or
more workflows or jobs whose `concurrency` group is the same text after
Unicode lowercasing, so `Deploy-Prod` and `deploy-prod` collide. Owners with
no `concurrency` block are ignored. Identical expression text collides,
including two copies of `${{ github.ref }}`.

A group that contains the exact placeholder `${{ github.workflow }}`, with
optional whitespace inside the braces, is compared only with owners in the
same workflow file. That context expands to the file's workflow name, so
`${{ github.workflow }}-${{ github.ref }}` in two files does not collide, while
the same text on a workflow lock and one of its jobs does. A longer expression
such as `${{ github.workflow || 'x' }}` is not partitioned.

`ci topology --format mermaid` still draws a separate lock for every group
that contains `${{ }}`, and joins only literal groups. This option treats
identical expression text as one lock. The diagram does not change.

Give each owner its own group. Include `${{ github.workflow }}` or another
value that differs per workflow, and use different text for a workflow lock
and a job lock in the same file.

## `forbidReusableWorkflowConcurrency`

`false` by default. This applies to
scalar and mapping locks, independent of the group expression or
`cancel-in-progress` value. Other triggers on the same workflow do not exempt it.
Job-level concurrency is allowed, as are workflow locks on ordinary callers.

The lock intent map cannot require absence of a workflow lock, and collision
detection only compares group text. Neither replaces this trigger-based ban.
The exported `WorkflowTopologyPolicyOptions` type describes the YAML options
used by CLI `check`, async `check({ root, config })`, and `analyzeProject()`
check reports; no extra invocation argument is needed.

### Limits

The ban uses the declared `workflow_call` trigger, including a mapping entry
with a null value or a trigger inherited through a YAML merge key. The ban
applies even when the workflow has no callers. When YAML cannot be parsed,
`check` records the file in `incomplete` and continues evaluating the other
workflows. To inspect the graph diagnostic, run `no-mistakes ci topology`.
It reports `malformed-workflow` on stderr. See the
[workflow topology command](../cli/ci-topology.md#exit-behavior).
