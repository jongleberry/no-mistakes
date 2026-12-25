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

## Configuration options and defaults

The shared `scope`, `projects`, `include`,
and `exclude` fields select applications. By default the rule selects direct
workflow YAML files under `.github/workflows/`.
The shared `message` field is shown before the diagnostic text without changing its file,
line, target, or finding/advisory channel. The default effort is `max`; requesting
`low` falls back to `max` with the standard analysis warning.

```yaml
rules:
  - rule: github-actions-job-permissions
    scope: repository
```

Set `options.requireWorkflowPermissions: true` to require a top-level
`permissions:` declaration. The default is `false`. A workflow with
permissions declared only on jobs still reports a finding. Add
`permissions: {}` at the workflow level and grant the required scopes to
each job. The finding attaches to the top-level `jobs:` line so a YAML
suppression can target it.

Set `options.defaultCeiling` (default: unset) and `options.ceilings` (default:
`{}`) to enforce a least-privilege permission ceiling per workflow or
`workflow#job`:

```yaml
rules:
  - rule: github-actions-job-permissions
    scope: repository
    options:
      defaultCeiling:
        contents: read
      ceilings:
        ".github/workflows/tests-web.yml#coverage":
          actions: read
```

Each ceiling map specifies the highest allowed level (`none`, `read`, or
`write`) per GitHub Actions permission scope; any scope omitted from an active
ceiling defaults to `none`. `ceilings` keys use repo-relative workflow paths
(`.github/workflows/name.yml`) or job selectors (`.github/workflows/name.yml#job`),
layered in order: `defaultCeiling` -> workflow ceiling -> `workflow#job`
ceiling, where each layer overrides only the scopes it specifies. Unlisted
workflows remain unchecked by ceilings unless `defaultCeiling` is set.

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

## Fix

Declare permissions on each job that needs a write grant. For a job that needs
only to read repository contents, for example:

```yaml
permissions:
  packages: write
jobs:
  test:
    permissions:
      contents: read
    runs-on: ubuntu-latest
```

Use `permissions: {}` for a job that needs no `GITHUB_TOKEN` access. Reusable
workflow callers should declare the minimum grant their called workflow needs;
the called workflow cannot elevate it.

## Analysis and uncertainty

The rule reports only definite writes that are inherited from an explicit
workflow permission declaration, plus any definite ceiling violations when
`defaultCeiling` or `ceilings` applies. Without an active ceiling, it does not
infer a default when the workflow permission block is absent; when a ceiling
applies and neither workflow nor job declares `permissions:`, that job cannot be
proven within the ceiling and routes through `options.unanalyzable`. Expressions,
null or malformed permission values, unresolved YAML merges, malformed YAML,
unreadable files, and job structures the analyzer cannot interpret are
unresolved rather than silently treated as safe.

Configure the shared `unanalyzable` policy as `report` (the default), `advise`,
or `ignore`. `report` returns unresolved cases as failing findings, `advise`
returns them as non-failing advisories, and `ignore` omits those uncertainty
diagnostics. Definite inherited writes and definite ceiling violations remain
findings under every policy.

The permission scopes the rule accepts are a fixed list of GitHub's scopes. A
scope GitHub adds later is reported as unresolved until the list is updated.
This fails safe: the rule never treats an unknown scope as harmless.

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Suppression

Use YAML comments with `no-mistakes-disable-line` or
`no-mistakes-disable-next-line` to suppress a finding at its reported line, or
`no-mistakes-disable-file` to suppress findings for the whole workflow file.
Inherited-write and inherited-ceiling findings are reported on the job id line,
so `no-mistakes-disable-line` only works on that line; a directive on the
`runs-on:` line is reported as an unused directive. Explicit job-level ceiling
violations and unresolved job permissions are reported on the job's
`permissions:` line. Otherwise put `no-mistakes-disable-next-line` above the
job or `permissions:` key. Unresolved workflow permission findings are
associated with the relevant declaration when one is available.

```yaml
permissions:
  id-token: write
jobs:
  # no-mistakes-disable-next-line github-actions-job-permissions
  test:
    runs-on: ubuntu-latest
```

When [`github-actions-runner-policy`](github-actions-runner-policy.md) is also
enabled and selects a workflow symlink that resolves outside the checkout,
shared suppression lookup ignores directives from that guarded path for every
workflow rule. Because `github-actions-job-permissions` still reads that
workflow, previously suppressed findings on it become active even when runner
policy sets `unanalyzable: ignore`.

## Related rules

[`github-actions-checkout-credentials`](github-actions-checkout-credentials.md)
checks whether checkout steps persist a write-capable token. This rule checks
whether a job inherits an explicit write grant, regardless of whether the job
contains a checkout step.
[`github-actions-script-expressions`](github-actions-script-expressions.md)
checks untrusted expressions embedded in scripts; permission isolation does
not replace that input-safety check.
