---
name: github-actions-rules
description: "Load before writing, reviewing, or debugging anything under .github/workflows (ci.yml, release.yml, publish.yml), a composite action, a required check, or a CI failure. Lists the defects to avoid and the patterns that need a stated reason: pinning, permissions, untrusted input, timeouts, gating on other workflows, required checks, concurrency, runners, masked failures in CI output."
---

# GitHub Actions rules

MUST NOT is a defect. SHOULD NOT needs a stated reason.

## Security

- SHOULD NOT reference external actions by tag or branch when a moving reference can change what runs without review. Pin the full commit SHA.
- SHOULD pin external container images by digest when builds must be reproducible.
- MUST NOT interpolate untrusted context values directly into shell or script source. Pass them through an environment variable and read them as data. Prefer the same approach for trusted values.
- MUST NOT check out or run pull-request code in a privileged `pull_request_target` or `workflow_run` workflow.
- MUST NOT act on `workflow_run` without validating the source workflow, repository, branch, head, and conclusion.
- SHOULD NOT grant write permissions at workflow level when only some jobs need them. Grant the minimum permissions to those jobs.
- MUST NOT persist checkout credentials unless a later step pushes; set `persist-credentials: false`.
- MUST NOT download and run bytes without a pinned checksum.
- MUST NOT run untrusted code on persistent self-hosted runners.

## Reliability

- SHOULD NOT leave jobs without `timeout-minutes`, or set one at or above the platform cap.
- MUST NOT give a step or job a timeout shorter than a waiter it runs when later code in that step or a later step handles the waiter's timeout (cleanup, rollback, or recovery). Size the step and job caps from the waiter's budget plus that handling; otherwise the cap kills the job first and recovery never starts.
- MUST NOT path-filter a required check; skipped jobs look missing. Use an always-reporting gate.
- MUST NOT report a required check as successful when its required validation failed or did not run.
- SHOULD NOT make a third-party reporting service's status (such as Codecov) a required check; it can fail or never report for reasons the change did not cause. Enforce the threshold in a CI job of your own, make that job required, then remove the third-party requirement.
- MUST NOT rely on implicit success for jobs that must run after a failure; check `needs.<job>.result`.
- SHOULD NOT cancel in-progress runs on the default branch when each commit needs check results; the cancelled commit is left without them.
- MUST NOT use a local action before checking out its repository, or workflow-only keys in composite steps.
- MUST NOT assume runner-local state survives on ephemeral runners; use keyed caches.
- MUST set `continue-on-error: true` on cache restores and `timeout-minutes` on the workflow step. For a composite action, set the timeout on the calling step. Build cold after a miss, failure or timeout so the restore cannot fail a required check or eject a queued change.
- SHOULD keep each entry at or below 1 GB unless a step comment gives cold and warm timings that justify a larger entry. Keep total usage below about half the repository's default 10 GB budget.
- SHOULD key large caches on the lockfile, toolchain, OS and architecture. Avoid hashing the project's own sources (for example `hashFiles('**/*.rs')`).
- SHOULD use `actions/cache/restore` on every branch and `actions/cache/save` only on the default branch after a cache miss.
- SHOULD NOT add a step that runs a tool (`node`, `python`, a compiler) to a job that neither sets that tool up nor runs on an image that provides it. When a change adds or edits a step, check every job that runs it, not only the job in the diff, and use the version the repository pins; a minimal image otherwise fails the step on every run.
- SHOULD NOT let a cached downloaded binary survive a version bump. Put the version in its path, or in the cache key with a checksum check before use, so a stale binary is never reused.
- SHOULD NOT publish container ports to fixed host ports on a runner shared by concurrent jobs. Use dynamically allocated ports to avoid collisions.
- SHOULD NOT use `continue-on-error` on a reporter whose output is the job's only result (such as a plan comment); fail loudly when it cannot publish, and skip reporters on cancelled runs. Otherwise reviewers never see the result, or a cancelled run posts a false failure. A soft-fail is fine where the token cannot post, such as a pull request from a fork.
- MUST NOT hold a mutation lease or external lock across a step that can fail unless the lease is always released or expires after a failure (for example, an expiry renewed while the mutation runs, plus an owner-checked release in an `always()` step), and stop the mutation when a renewal fails; one early failure otherwise strands it, and later runs are refused or stay pending, while a mutation that outlives its lease can overlap the next holder's.
- SHOULD NOT make one component's deploy wait for, share a lease or concurrency group with, or require the result of another component's deploy. Scope every lock to its component, and give a deliberately global operation its own path that excludes only the deploys it conflicts with; otherwise unrelated components serialize and one stuck run blocks them all.
- SHOULD NOT make a deploy require that another infrastructure root was applied first; a fresh environment or a skipped apply then fails the deploy with an error that does not name the missing step. When the dependency is unavoidable, check for it first and fail with a message that names the root to apply.
- SHOULD NOT deploy or publish a revision other than the commit GitHub lists the run under (for `workflow_run`, the default branch's head when it fired; or a SHA from a dispatch input) without setting `run-name` to the revision or version it ships. `run-name` reads only the `github` and `inputs` contexts, so when a job works out the version (a release that bumps, then publishes), write it to the job summary. Otherwise a reader checking what shipped takes the listed commit for it.
- MUST NOT hide stderr, quiet output, or add retries that mask a root cause.
- SHOULD NOT rerun a flaky job without first checking the failure for a cause. A platform outage or job that never started may warrant a rerun.
- SHOULD NOT use large or extra-OS runners without a runtime reason.
- SHOULD NOT assert exact action SHAs or versions in tests; assert identity and SHA shape.
- SHOULD NOT parse workflow YAML with regexes; use a YAML parser.

Use opt-in [`github-actions-cache-setup-policy`](https://github.com/jongleberry/no-mistakes/blob/main/docs/rules/github-actions-cache-setup-policy.md)
when cache keys must follow an ordered template or selected setup actions need
individual step deadline caps.
