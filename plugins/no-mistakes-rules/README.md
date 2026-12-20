# no-mistakes-rules

Short lists of things a coding agent must not do. Each skill covers one topic
and loads only when that topic comes up.

- **MUST NOT**: a defect. Fix it before handoff.
- **SHOULD NOT**: allowed only with a stated, measured reason.

| Skill | Covers |
|---|---|
| `testing-rules` | Assertions, mocks, isolation, timing, fixtures, snapshots |
| `playwright-rules` | Browser tests: waits, locators, test ids, setup |
| `postgresql-rules` | Queries, locks, transactions, schema, migrations, partitioning |
| `queue-rules` | Producers, workers, leases, sweeps, bounded iteration |
| `typescript-rules` | Async, errors, mutation, dead paths, Node IO, Redis, packages |
| `react-rules` | React and Next.js |
| `rust-rules` | Lints, tests, parallelism, hot loops, builds |
| `github-actions-rules` | Pinning, permissions, timeouts, polling, required checks, leases, deploy coupling |
| `dependency-rules` | Manifests, lockfiles, publishing, Dependabot |
| `security-rules` | Secrets, auth, SSRF, injection, API shape |
| `infra-rules` | Infrastructure as code, apply and rollback, runtime, fixed waits, ops scripts, shell |
| `integrations-rules` | Third-party APIs, webhooks, retries, payload mapping |
| `rollout-rules` | Feature flags, deploy order, API and message compatibility, tables, services and write paths no entry point reaches |
| `observability-rules` | Logs, metrics, alerts, context binding, evidence for claims |
| `native-app-rules` | Swift and .NET apps |
| `code-hygiene-rules` | Lint, type-check and coverage suppressions; stale, restating and commented-out code comments |

Many rules are enforced by the `no-mistakes` CLI checks and
`eslint-plugin-no-mistakes`; this plugin states them for code an agent is about
to write, before any check runs. Install the `no-mistakes` plugin for the
analysis commands.

## Plan-mode reminder

The first time a Claude Code session is in plan mode, the plugin adds one
paragraph to the agent's context. It asks the agent to load the `*-rules`
skills that match what the plan will change, and to check the plan against
them. A plan is cheaper to fix than the code built from it. The reminder fires
on the first prompt sent in plan mode. It is meant to fire too when the agent
switches into plan mode itself, but that path is untested. It is silent in
every other mode and after the first time in a session.

- It runs `node` on every prompt, in every mode, and prints nothing outside
  plan mode. Without `node` on `PATH` it does nothing and reports no error.
- Each session that reaches plan mode leaves one empty marker file in the
  system temp directory, named by session id. The plugin never deletes it; the
  operating system's temp cleanup does.
