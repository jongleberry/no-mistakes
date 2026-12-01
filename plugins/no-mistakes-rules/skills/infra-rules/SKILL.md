---
name: infra-rules
description: "Load before writing or reviewing infrastructure and ops code: OpenTofu or Terraform, IAM policies, secrets stores, provisioning or cleanup scripts, deploy and rollback scripts, shell scripts, health probes, fixed waits or sleeps in handlers and jobs, or code whose correctness depends on how many instances run. Lists the defects to avoid and the patterns that need a stated reason."
---

# Infrastructure and shell rules

MUST NOT is a defect. SHOULD NOT needs a stated reason.

## Infrastructure as code

- MUST NOT apply, force-unlock, or mutate live infrastructure without authorization for that environment.
- SHOULD apply a reviewed saved plan when changes require plan review.
- MUST NOT post sensitive plan output in PRs or shared notes.
- SHOULD NOT provision long-lived IAM users when the workload supports temporary credentials.
- MUST NOT use IAM wildcard resources without a reason beside the statement.
- SHOULD NOT scope a statement only to a tag-conditioned or named resource for an action the provider also authorizes against a parent or account-level resource. Grant the parent in its own statement, with a reason; the gap shows up only on first real use, mid-apply.
- SHOULD NOT grant an IAM permission and use it in the same apply. Land the grant in an earlier reviewed apply, or expect propagation failures and re-plan; IAM is eventually consistent, so the first use can fail with an access error and leave partial state.
- MUST NOT make a data source or provider function that writes a plan-time artifact (such as an archive) depend on a resource created in the same plan when applying a saved plan; the read is deferred to apply, so the artifact is missing from the saved plan and verification fails. When apply runs in another job, also hand the artifact to it with the plan.
- SHOULD NOT combine a destroy with the policy or guard change that permits it in one reviewed plan. Converge the grant or guard first, destroy in a separate saved plan, and remove any one-time allowlist entry after that apply; otherwise the plan fails or passes only because a refresh was hidden.
- SHOULD NOT make deploy or recovery code discover an IaC-owned identifier by tag search, listing, or pattern match. Publish it from IaC (an output or parameter entry), read it directly, and fail loudly naming the value when it is missing; discovery is slow, eventually consistent, and silent.
- SHOULD NOT roll back by restoring a task definition, launch template, or similar snapshot recorded before an apply. Rebuild from the current IaC-owned configuration and restore only the code (the image); the snapshot can point at secrets or hosts the apply deleted. To undo a bad configuration change, apply the previous IaC revision through review. Exception: the apply changed nothing the snapshot references.
- SHOULD NOT make other systems depend on generated names that can change without updating those systems. Publish a stable identifier or update references with the resource.
- SHOULD NOT store browser-visible configuration in a secret store unless the deployment needs it there. Treat values delivered to the browser as public.

## Runtime

- MUST NOT run side-effecting scheduled work from an in-process timer in a service with more than one replica; use a scheduler that runs it once.
- MUST NOT make a liveness probe check a shared dependency; one outage restarts every instance.
- SHOULD NOT keep state that request correctness depends on (sessions, uploads, counters, locks) in process memory or on local disk; the next request may land on another instance.
- SHOULD NOT put a fixed wait (a sleep, or a delay before acting) in a handler, job, or workflow step. React to the event or state change instead, for example de-duplicating with an atomic claim on current state (such as whether a newer deployment is already in progress) and deferring with a waiter or the event source's retry. When a delay is truly required, make it event-driven and document why; a fixed sleep bills idle time, makes the timeout the failure mode, and runs N sleeps and N full actions for N events.
- SHOULD NOT open a database connection per request; pool, and size the pool against the database limit across all instances.

## Scripts and shell

- SHOULD NOT make destructive scripts act by default on persistent resources. Provide a preview before applying changes.
- SHOULD NOT make provisioning unsafe to retry after a partial failure.
- MUST NOT persist registration tokens or read credential files; fetch at runtime and use immediately.
- MUST NOT append duplicate shell startup lines on rerun.
- SHOULD NOT ship shell scripts with unresolved ShellCheck findings. Document any justified suppression.
- MUST NOT assign shell read-only names such as zsh `status`; expand arrays safely under `set -u`.
