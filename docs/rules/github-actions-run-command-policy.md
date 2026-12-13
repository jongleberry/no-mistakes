<!-- cspell:ignore ccore nohup pwsh XGET -->

# `github-actions-run-command-policy`

## Why and when

Workflow and composite-action `run` scripts invoke CLIs whose safe use depends
on specific flags or argument shapes:

- `gh api` with `-f` or `-F` silently switches to `POST` unless `--method` (or
  `-X`) is passed.
- A hand-built `?key=value` query string inside a `gh api` endpoint mixes
  untrusted or interpolated data with query syntax instead of using structured
  `-f` / `-F` fields and `--method GET`.
- A CI `git commit` should pass `-c core.hooksPath=/dev/null` so checked-out
  repository hooks cannot execute.

This rule is opt-in and has no hardcoded commands. A repository declares the
exact commands, required arguments or argument pairs, forbidden argument
patterns, and messages it wants to enforce.

## What it catches

The rule parses `run` scripts in workflow files directly under
`.github/workflows/*.{yml,yaml}` and composite actions under
`.github/actions/**/action.{yml,yaml}` using the shared shell script parser.
When `options.shellFiles` is configured, it also scans matching standalone shell
scripts with the same parser, policy evaluation, abstentions, and suppressions.

The check matches executable names and subcommands, including commands
behind shell wrappers or inside literal shell scripts. It distinguishes flag
values from positional arguments. If a dynamic word could supply a missing
requirement or exemption, the rule abstains and reports uncertainty according
to the policy.

## Valid example

In this example the policy requires an explicit HTTP method for field
arguments, rejects query strings in endpoint paths and checks the Git hooks
setting on commits. Explicit `--method GET` / `-X GET`, `?` inside a flag
value rather than the endpoint positional, `-c core.hooksPath=/dev/null`, and
commands not in the policy all pass:

```yaml
# .github/workflows/ci.yml
name: Release
on: push
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - run: gh api --method GET -f x=1 repos/my-org/my-repo/labels
      - run: gh api -X GET -F per_page=100 -f "note=why?" repos/my-org/my-repo/labels
      - run: 'git -c core.hooksPath=/dev/null commit -m "chore: update"'
      - run: git status
```

## Counterexample

Missing `--method` with `-f`, a query string in the positional endpoint, and a
commit without `-c core.hooksPath=/dev/null` are all reported:

```yaml
# .github/workflows/ci.yml
name: Release
on: push
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - run: gh api -f x=1 repos/my-org/my-repo/labels
      - run: gh api "repos/my-org/my-repo/labels?per_page=100"
      - run: 'git commit -m "chore: update"'
```

## Related rules

- [`gh-api-argument-safety`](../eslint-rules/gh-api-argument-safety.md) checks
  TypeScript and JavaScript `gh api` invocations in ESLint and Oxlint.
- [`github-actions-action-input-policy`](github-actions-action-input-policy.md)
  enforces required and banned `with:` inputs on configured `uses:` actions.
- [`github-actions-download-integrity`](github-actions-download-integrity.md)
  shares the same shell script parser for download verification.
- [`github-actions-script-expressions`](github-actions-script-expressions.md)
  rejects untrusted `${{ }}` interpolation in `run` scripts.

## Invalid UTF-8

Invalid UTF-8 bytes in workflow YAML, action YAML, or selected `shellFiles`
scripts are decoded lossily so definite command-policy violations in the same
file are still reported.
