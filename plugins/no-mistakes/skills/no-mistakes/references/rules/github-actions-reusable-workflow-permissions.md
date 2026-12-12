# `github-actions-reusable-workflow-permissions`

## Why and when

Checks that jobs calling local reusable workflows grant the permissions their
callees request. A reusable workflow can maintain or reduce its caller's
token grant. GitHub rejects a request to elevate that grant when it starts the
call. [GitHub's reusable workflow permissions](https://docs.github.com/en/actions/reference/workflows-and-actions/reusing-workflow-configurations#access-and-permissions-for-nested-workflows)

## Configuration: options and defaults

```yaml
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
```

The rule is opt-in and has no rule-specific options. The shared
`scope`, `projects`, `include`, and `exclude` settings select callers.
The rule resolves same-repository `./.github/workflows/` and
`$/.github/workflows/` references to YAML files in the repository inventory,
including targets outside the caller's include filter. Remote calls are
outside its scope. For each caller or local callee selected by runner policy in
the same request, permission checks require that workflow to resolve inside the
checkout. Rejected paths follow `options.unanalyzable`.

## What it catches

A job's explicit permissions replace the workflow grant. A job with no block
inherits the workflow grant. The rule compares that grant against the strongest
explicit request for each scope across the called workflow's jobs, including
requests those jobs inherit from the called workflow. A `write` grant satisfies
a `read` request. Unspecified scopes in an explicit block grant no access.
`read-all` and `write-all` respect scope-specific capabilities. Callee jobs with
no declaration at either level inherit the caller's grant.

When a caller has no explicit grant and the callee requests a scope, the rule
uses the shared `options.unanalyzable` policy because repository or event
defaults may affect the grant. Missing or unreadable local workflows and
permissions that cannot be resolved statically use the same policy.

## Counterexample

A caller with a read-only grant calls a workflow that publishes a package.

```yaml
# .github/workflows/release.yml
on: push
permissions:
  contents: read
jobs:
  release:
    uses: ./.github/workflows/publish.yml
```

The called workflow declares its package write request.

```yaml
# .github/workflows/publish.yml
on:
  workflow_call:
jobs:
  publish:
    runs-on: ubuntu-latest
    permissions:
      packages: write
    steps:
      - run: echo publish
```

## Valid example

The caller grants the package write access requested by the called workflow.

```yaml
# .github/workflows/release.yml
on: push
permissions:
  contents: read
jobs:
  release:
    uses: ./.github/workflows/publish.yml
    permissions:
      packages: write
```

```yaml
# .github/workflows/publish.yml
on:
  workflow_call:
jobs:
  publish:
    runs-on: ubuntu-latest
    permissions:
      packages: write
    steps:
      - run: echo publish
```

## Fix

Grant `packages: write` on the calling job if the callee needs it. Retain any
other scopes the callee requests when replacing the inherited block. If the
callee can do its work without that access, reduce its request instead.

## Suppression

Use `no-mistakes-disable-file github-actions-reusable-workflow-permissions` for
a caller file, or put a line directive on the calling job key.

```yaml
jobs:
  # no-mistakes-disable-next-line github-actions-reusable-workflow-permissions: approved exception
  release:
    uses: ./.github/workflows/publish.yml
```

CLI: `no-mistakes check --root . --format json`. Node API: `check()`.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

- [`github-actions-job-permissions`](github-actions-job-permissions.md) checks the workflow and job declarations themselves.
