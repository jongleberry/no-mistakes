# `github-actions-secret-allowlist`

## Why and when

Use this rule to restrict which repository or environment secrets a GitHub
Actions workflow or individual job may reference. For example, keep
fork-triggered static-analysis workflows free of repository secrets (`[]`), or
allow deploy credentials only on the deploy job and not on the build job.

## What it catches

The rule scans direct workflow YAML files under `.github/workflows/*.yml` and
`.github/workflows/*.yaml` in the rule’s scope. When a governed
workflow or job references `${{ secrets.NAME }}` or `${{ secrets['NAME'] }}`
in `env:`, `with:`, `run:`, `secrets:` mappings, `if:` conditions, or any other
workflow/job field outside its allowlist (and outside
`options.builtInExemptions`), every disallowed occurrence is reported.

For a governed job, the rule also inspects local composite actions called via
`uses: ./...` (recursively across composite action steps) and reports any
disallowed secret referenced inside them. Reusable workflow calls (`uses:` at
job level) with `secrets: inherit` are reported as definite findings because
they forward all caller secrets.

By default, unlisted workflows and jobs are unchecked for gradual adoption.
With `unlistedWorkflows: deny`, a missing workflow entry acts like `[]`, so a
new workflow cannot silently start using repository secrets. A job-only entry
still permits its named secrets while sibling jobs get the empty list.
When a workflow is listed without a job-specific
entry, every job in that workflow inherits the workflow allowlist; when a
`workflow#job` entry is present, it replaces the workflow allowlist for that job
(for example, widening `[]` on a deploy job or tightening a job to `[]`).

Secrets read indirectly by external scripts from an inherited process
environment without a `${{ secrets.* }}` YAML reference are out of scope.

## Options and defaults

The rule is off by default.

- `options.unlistedWorkflows` accepts `ignore` (default) or `deny`. With
  `deny`, an omitted or empty `allowed` map covers all selected workflows.
  Excluded files stay outside the rule.

- `options.allowed` (default: `{}`): mapping from repo-relative workflow path
  (`.github/workflows/name.yml`) or job selector (`.github/workflows/name.yml#job`)
  to a list of allowed secret names (matched case-insensitively). Use `[]` to
  forbid all non-exempt secrets.
- `options.builtInExemptions` (default: `["GITHUB_TOKEN"]`): list of secret
  names always permitted across governed workflows and jobs. Pass `[]` to
  disallow `GITHUB_TOKEN` as well unless explicitly listed in `allowed`.

```yaml
rules:
  - rule: github-actions-secret-allowlist
    scope: repository
    options:
      allowed:
        ".github/workflows/static-code-analysis.yml": []
        ".github/workflows/deploy.yml": []
        ".github/workflows/deploy.yml#deploy":
          - DEPLOY_TOKEN
```

## Valid example

`static-code-analysis.yml` uses only `secrets.GITHUB_TOKEN` (exempt by default),
and `deploy.yml#deploy` uses only its allowlisted `DEPLOY_TOKEN`:

```yaml
# .github/workflows/deploy.yml
jobs:
  lint:
    runs-on: ubuntu-latest
    env:
      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
    steps:
      - run: pnpm lint
  deploy:
    runs-on: ubuntu-latest
    env:
      DEPLOY_TOKEN: ${{ secrets.DEPLOY_TOKEN }}
    steps:
      - run: ./scripts/deploy.sh
```

## Counterexample

A workflow listed with `[]` references `secrets.API_KEY` in `env:`, `with:`,
and `run:`, producing three findings:

```yaml
# .github/workflows/static-code-analysis.yml
jobs:
  lint:
    runs-on: ubuntu-latest
    env:
      API_KEY: ${{ secrets.API_KEY }}
    steps:
      - uses: actions/checkout@v4
        with:
          token: ${{ secrets.API_KEY }}
      - run: echo ${{ secrets.API_KEY }}
```

## Fix

For an unlisted workflow, add its path to `options.allowed` with only the
secrets it needs, or `[]` if it needs none. Remove any remaining forbidden reads.

Remove the disallowed `secrets.*` references, move the secret-using step to a
separate job whose `workflow#job` allowlist includes that secret, or add the
secret name to `options.allowed` if that workflow or job legitimately needs it.
For reusable workflow calls, replace `secrets: inherit` with an explicit
`secrets:` mapping passing only allowlisted secrets.

## Analysis and uncertainty

Dynamic secret selectors (`secrets[inputs.name]`), whole-context references
(`toJSON(secrets)`), unclosed `${{` expressions, YAML merge keys (`<<`),
non-mapping job/workflow structures, malformed YAML, and unreadable local
action or workflow files follow the shared `options.unanalyzable` policy
(`report` by default, or `advise` / `ignore`). Definite disallowed secret
references and `secrets: inherit` remain findings under every policy.

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Suppression

Use YAML comments with `no-mistakes-disable-line` or
`no-mistakes-disable-next-line` at the reported reference line, or
`no-mistakes-disable-file` at the top of the workflow or composite action file:

```yaml
jobs:
  lint:
    runs-on: ubuntu-latest
    env:
      # no-mistakes-disable-next-line github-actions-secret-allowlist
      API_KEY: ${{ secrets.API_KEY }}
```

## Related rules

- [`workflow-topology-policy`](workflow-topology-policy.md) checks
  repository-wide secret declarations via `secretInventory` and reusable-call
  bindings via `forbidSecretsInherit`.
- [`github-actions-env-policy`](github-actions-env-policy.md) restricts `env:`
  variable names regardless of where their values come from.
- [`github-actions-job-permissions`](github-actions-job-permissions.md)
  restricts `GITHUB_TOKEN` scope permissions per workflow and job.
