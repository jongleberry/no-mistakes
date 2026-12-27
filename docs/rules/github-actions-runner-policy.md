# `github-actions-runner-policy`

## Why and when

Enforces an explicit runner label policy across GitHub Actions workflow files
under `.github/workflows/`. `actionlint` accepts every GitHub-hosted runner
label, so it cannot express an exact allowlist, per-job label pins, exact job
sets for specialized runners, or restrictions on `services:` and `uses:`
prefixes for sensitive or constrained runner fleets.

## What it catches

- Any job whose `runs-on` resolves to a label outside `allowedLabels`.
- Any job using a YAML sequence `runs-on: [...]` array (directly, under a
  mapping's `labels: [...]`, or via a `strategy.matrix` value), because GitHub
  matches label arrays as AND-sets that bypass single-label allowlists.
- Static `strategy.matrix` candidates referenced by `runs-on: ${{ matrix.<key> }}`
  (including nested `matrix.<obj>.<field>`, interpolated strings such as
  `fleet-${{ matrix.size }}`, and static `matrix.include` / `matrix.exclude`).
  A mapping with only a resolvable `labels` expression also contributes its
  resolved runner labels. Extra mapping fields can produce an
  `unanalyzable` result while confirmed labels still produce policy findings.
  Other unresolved dynamic expressions, unsupported mappings, YAML merge
  keys (`<<`), and invalid workflow YAML follow the `unanalyzable` policy.
  When some matrix rows can be resolved, the rule checks their known labels.
  Static exclusions prune rows before the expansion limit is applied. Use a quoted YAML string to preserve runner
  label digits such as `007` in a matrix value. Plain numbers are converted to
  their numeric representation. Actions treats binary-looking values such as
  `0b10` and signed radix-prefixed values such as `+0x10` as text. Matrices that exceed the static analysis limits follow the
  same `unanalyzable` policy. On exclusion comparison or traversal-work exhaustion, the rule keeps
  verified labels when includes cannot change them. Dynamic includes preserve
  labels derived entirely from original matrix axes. When matrix membership is
  unresolved, the rule checks a literal runner label against the allowlist,
  restrictions, and prohibited job assignments. With only `allowedLabels`, a
  dynamic axis or include cannot change a literal label, so the rule reports
  only disallowed labels. Expected assignments such as `requiredJobs` require
  a verified surviving row. A proven-empty matrix contributes no labels.
  Restricted-action checks use workflow-wide work and finding limits across
  reused jobs and step lists. The separate limit on retained suppression records
  does not stop action checks.
  When either finding cap drops a known unsuppressed violation, the workflow-level
  overflow report remains a finding even with `unanalyzable: advise` or
  `unanalyzable: ignore`.
- Reusable workflow caller jobs (`uses:` with no `runs-on:`) are skipped; called
  workflows present in the scanned scope are checked directly (remote workflows
  in other repositories are not fetched).
- Jobs violating `requiredJobs`, `exactLabelJobs`, or `restrictedLabels`
  (`services:` or `disallowedActionPrefixes`).

## Counterexample

```yaml
# .github/workflows/ci.yml
name: CI
on: push
jobs:
  hosted:
    runs-on: ubuntu-latest
    steps:
      - run: echo test
  array-job:
    runs-on: [self-hosted, linux]
    steps:
      - run: echo test
  constrained:
    runs-on: fleet-small
    services:
      db:
        image: postgres:16
    steps:
      - uses: docker://alpine:3.20
```

## Valid example

```yaml
# .github/workflows/ci.yml
name: CI
on: push
jobs:
  lint:
    runs-on: fleet-small
    steps:
      - run: echo ready
  build:
    runs-on: fleet-large
    services:
      db:
        image: postgres:16
    steps:
      - run: echo ready
  deploy:
    runs-on: fleet-large
    steps:
      - run: echo ready
  train:
    runs-on: fleet-gpu
    steps:
      - run: echo ready
```

```yaml
# .github/workflows/nightly.yml
name: Nightly
on: workflow_dispatch
jobs:
  eval:
    runs-on: fleet-gpu
    steps:
      - run: echo ready
```

## Related rules

- [`github-actions-job-permissions`](github-actions-job-permissions.md)
- [`github-actions-reusable-workflow-permissions`](github-actions-reusable-workflow-permissions.md)

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-runner-policy.md).
