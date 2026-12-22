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

## Related rules

- [`workflow-topology-policy`](workflow-topology-policy.md) checks
  repository-wide secret declarations via `secretInventory` and reusable-call
  bindings via `forbidSecretsInherit`.
- [`github-actions-env-policy`](github-actions-env-policy.md) restricts `env:`
  variable names regardless of where their values come from.
- [`github-actions-job-permissions`](github-actions-job-permissions.md)
  restricts `GITHUB_TOKEN` scope permissions per workflow and job.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-secret-allowlist.md).
