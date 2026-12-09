# `github-actions-runner-policy`

## Why and when

Enforces an explicit runner label policy across GitHub Actions workflow files
under `.github/workflows/`. `actionlint` accepts every GitHub-hosted runner
label, so it cannot express an exact allowlist, per-job label pins, exact job
sets for specialized runners, or restrictions on `services:` and `uses:`
prefixes for sensitive or constrained runner fleets.

## Configuration

The rule is opt-in (off by default) and configured under `rules:` in
`.no-mistakes.yml`:

```yaml
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      allowedLabels:
        - fleet-small
        - fleet-large
        - fleet-gpu
      requiredJobs:
        "ci.yml:build": fleet-large
        deploy: fleet-large
      exactLabelJobs:
        fleet-gpu:
          - ci.yml:train
          - nightly.yml:eval
      restrictedLabels:
        fleet-small:
          disallowServices: true
          disallowedActionPrefixes:
            - "docker://"
            - "third-party/"
      excludePaths:
        - ".github/workflows/legacy.yml"
```

### Options

| Option             | Type                                                                                  | Meaning                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| ------------------ | ------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `allowedLabels`    | `string[]` (optional)                                                                 | Exact allowlist of permitted runner labels. Any other label fails, including GitHub-hosted labels such as `ubuntu-latest`. When specified, must be non-empty.                                                                                                                                                                                                                                                                                               |
| `requiredJobs`     | `Record<string, string>`                                                              | Maps a job identifier (`<workflow-file>:<job-id>` such as `ci.yml:build`, or a bare `<job-id>`) to its only permitted runner label. Reports a finding when the job uses another label, is missing, or has no surviving matrix combination. An unmatched bare ID does not produce a missing-job finding if any workflow is excluded or could not be analyzed at the workflow level. Prefer a workflow-qualified ID when the job belongs to a known workflow. |
| `exactLabelJobs`   | `Record<string, string[]>`                                                            | Maps a runner label to the exact set of workflow-qualified jobs (`<workflow-file>:<job-id>`, such as `ci.yml:test`) permitted to run on that label. Reports both unexpected jobs running on that label and expected jobs not running on it.                                                                                                                                                                                                                 |
| `restrictedLabels` | `Record<string, { disallowServices?: boolean, disallowedActionPrefixes?: string[] }>` | Per-label restrictions. When `disallowServices: true`, jobs on that label may not declare `services:`, including null or empty mappings. Reports any step whose `uses:` starts with a configured prefix, ignoring case. For repository actions, it checks both the written reference and the reference with runner-normalized path separators.                                                                                                              |
| `excludePaths`     | `string[]`                                                                            | Repository-relative globs, such as `.github/workflows/legacy.yml`, excluded from all runner policy checks, including `requiredJobs` and `exactLabelJobs`.                                                                                                                                                                                                                                                                                                   |

The shared `scope`, `include`, `exclude`, and `options.unanalyzable`
(`report` | `advise` | `ignore`, default `report`) settings also apply.
Workflow-qualified `requiredJobs` and `exactLabelJobs` selectors follow the
same application scope and path filters even when the excluded workflow file
is absent.
`exactLabelJobs` and `restrictedLabels` match runner identities without regard
to case. `allowedLabels` and the labels configured in `requiredJobs` keep
exact spelling checks.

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
  restrictions, and prohibited job assignments. Expected assignments require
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

## Fix

- Replace disallowed or array `runs-on` values with a single label from
  `allowedLabels`.
- Align `runs-on` with `requiredJobs` and `exactLabelJobs` (or update the
  configured job lists when intentionally moving jobs).
- Move jobs needing `services:` or disallowed actions onto an unrestricted
  runner label, or remove the disallowed `services:` / `uses:` entry.

## Suppression

Use `no-mistakes-disable-file github-actions-runner-policy` for a workflow
file. Place `no-mistakes-disable-line` on the reported line or
`no-mistakes-disable-next-line` immediately before it. For a missing
workflow-qualified job in an existing workflow, use the `jobs:` line.
A missing bare `requiredJobs` ID has no workflow file for a suppression
directive. Update the rule configuration to make an exception.
Workflow-level budget reports use line zero. A file-level directive suppresses
these reports along with the workflow’s other runner-policy findings.
When suppressed detail reaches its per-workflow budget, `--include-suppressed`
retains a compact record for each newly consumed directive.

For workflows selected by runner policy, suppression lookup and directive
auditing read sources inside the checkout. A selected workflow symlink that
resolves outside the checkout follows the rule’s `unanalyzable` policy, shared
suppression lookup ignores directives from that guarded path for any workflow
rule (including `github-actions-job-permissions` and
`github-actions-job-timeouts`) even when `unanalyzable` is `ignore`, and the
shared directive audit skips that external target without reading it or
emitting an `unused-disable-directive` diagnostic.

```yaml
jobs:
  legacy:
    # no-mistakes-disable-next-line github-actions-runner-policy: approved exception
    runs-on: ubuntu-latest
    steps:
      - run: echo legacy
```

CLI: `no-mistakes check --root . --format json`. Node API: `check()`.

## Related rules

- [`github-actions-job-permissions`](github-actions-job-permissions.md)
- [`github-actions-reusable-workflow-permissions`](github-actions-reusable-workflow-permissions.md)
