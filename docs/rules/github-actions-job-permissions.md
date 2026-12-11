# `github-actions-job-permissions`

## Why and when

Use this rule to keep a workflow-level write grant from silently applying to
every job. A job that needs a write permission should declare that permission
at the job so other jobs do not inherit it. This also makes the caller's
permission boundary visible when a job calls a reusable workflow.

GitHub lets workflow and job `permissions` set `read`, `write`, or `none` for
token scopes. A write grant includes read access, and `id-token: write` allows
the job to request an OIDC token. When a permissions map is specified, scopes
omitted from that map are set to `none`. See GitHub's [workflow syntax
reference](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions) and [reusable workflow
permissions](https://docs.github.com/en/actions/reference/workflows-and-actions/reusing-workflow-configurations#supported-keywords-for-jobs-that-call-a-reusable-workflow).

## What it catches

The rule examines direct `.github/workflows/*.yml` and
`.github/workflows/*.yaml` files selected by the rule application's shared
`include` and `exclude` filters. It reports each job that inherits an explicit
workflow-level write grant because the job has no `permissions` key. This
includes `write-all`, permission mappings with a `write` value, and
`id-token: write`. Jobs that call reusable workflows with `uses:` are checked
too, because the caller's token permissions are passed to the called workflow
and can only be maintained or reduced there.

A job-level `permissions` declaration prevents this inheritance finding. An
empty map (`permissions: {}`) gives the job no token permissions, and a static
job map such as `contents: read` defines the job's own grant set.

When configured with `options.defaultCeiling` or `options.ceilings`, the rule
also enforces a least-privilege permission ceiling per workflow or `workflow#job`.
Any job whose effective grant (its own `permissions:` block, or the inherited
workflow `permissions:` block) exceeds the ceiling for any scope—including
`write-all` and `read-all`, which resolve per scope—is reported. Without
configured ceilings, explicit job grants are not compared against a separate
least-privilege policy.

The rule only reasons from permission declarations in the workflow. When no
ceiling applies to a job and neither the workflow nor the job declares
permissions, it makes no claim about the effective `GITHUB_TOKEN` permissions:
repository, organization, and event defaults are outside this check. When a
ceiling applies to a job with neither workflow nor job `permissions:`, the job
is reported through `options.unanalyzable` because its grant cannot be verified.

## Valid example

The workflow has an explicit write grant, and the job declares its own
permissions instead of inheriting it:

```yaml
permissions:
  contents: write
jobs:
  publish:
    permissions:
      contents: write
    runs-on: ubuntu-latest
    steps:
      - run: echo publish
```

An empty job map also opts that job out of workflow-level grants:

```yaml
permissions:
  id-token: write
jobs:
  test:
    permissions: {}
    runs-on: ubuntu-latest
    steps:
      - run: echo test
```

## Counterexample

`id-token: write` is a write grant. Since `test` has no job-level permissions,
it inherits the grant:

```yaml
permissions:
  id-token: write
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - run: echo test
```

The same applies to reusable-workflow callers:

```yaml
permissions:
  packages: write
jobs:
  publish:
    uses: example-org/workflows/.github/workflows/publish.yml@v1
```

## Related rules

[`github-actions-checkout-credentials`](github-actions-checkout-credentials.md)
checks whether checkout steps persist a write-capable token. This rule checks
whether a job inherits an explicit write grant, regardless of whether the job
contains a checkout step.
[`github-actions-script-expressions`](github-actions-script-expressions.md)
checks untrusted expressions embedded in scripts; permission isolation does
not replace that input-safety check.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-job-permissions.md).
