# `github-actions-env-policy`

## Why and when

`env:` at workflow, job or step scope changes how every shell and tool in its
reach starts. `BASH_ENV` makes each non-interactive `bash` step source a file.
`NODE_OPTIONS` injects options into every Node process. Use this rule when a
repository wants specific values pinned, or specific names kept out entirely.
The checker hardcodes no names. A repository opts in by listing them.

## What it requires

`required` maps an env name to the only value it may have wherever it is set.
`forbidden` lists names that must not appear. Names are case-sensitive. Absence
of a required name is not reported: the rule judges values that are written, so
a step that never sets `BASH_ENV` stays silent.

The policy applies to `env:` at workflow scope, job scope, step scope, and in
steps under `runs.steps` of a composite action. A required value written as `${{ }}`
cannot be judged statically, so it is never a required-value mismatch. The rule
reports it as unanalyzable instead (see below). A forbidden name is still a
finding when its value is an expression, because the name alone is the violation.
Numbers and booleans compare as their string forms. A mapping
or list value is a mismatch. Names that appear only inside a `run:` string, and
names that are not configured, are never reported.

Set `unused` to opt in to unused-env analysis. The check reads `${{ env.NAME }}`
expressions, shell and PowerShell variables in `run:` blocks, `with:` input
values, and tracked scripts and local actions invoked in the variable's scope.
JavaScript, Python, and shell files are parsed for environment reads. A name is
reported only when every possible reader in scope is visible and none reads it.
Remote actions, reusable workflows without analyzable tracked code, dynamic
commands, unsupported languages, missing or untracked files, unparsable files,
and dynamic whole-environment access are opaque: the variable is not called
unused, and the unanalyzable policy records why. `unused.allow` names tools
known to read a variable outside visible code.

## Valid example

```yaml
env:
  BASH_ENV: /dev/null
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - name: mentions names only in a script
        run: echo "NODE_OPTIONS=--inspect"
      - name: name outside the policy
        env:
          OTHER_OPTIONS: --inspect
        run: echo ok
```

## Counterexample

With `required: { BASH_ENV: /dev/null }` and `forbidden: [NODE_OPTIONS]`:

```yaml
env:
  BASH_ENV: ./setup.sh
jobs:
  build:
    runs-on: ubuntu-latest
    env:
      NODE_OPTIONS: --max-old-space-size=4096
    steps:
      - run: echo hello
```

## Related rules

[`github-actions-action-input-policy`](github-actions-action-input-policy.md)
applies the same require-or-ban policy to `with:` inputs.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-env-policy.md).
