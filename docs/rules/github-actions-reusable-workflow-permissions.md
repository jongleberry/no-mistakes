# `github-actions-reusable-workflow-permissions`

## Why and when

Checks that jobs calling local reusable workflows grant the permissions their
callees request. A reusable workflow can maintain or reduce its caller's
token grant. GitHub rejects a request to elevate that grant when it starts the
call. [GitHub's reusable workflow permissions](https://docs.github.com/en/actions/reference/workflows-and-actions/reusing-workflow-configurations#access-and-permissions-for-nested-workflows)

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

## Related rules

- [`github-actions-job-permissions`](github-actions-job-permissions.md) checks the workflow and job declarations themselves.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-reusable-workflow-permissions.md).
