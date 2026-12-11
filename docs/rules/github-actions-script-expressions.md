# `github-actions-script-expressions`

## Why and when

Use this rule when a workflow or composite action builds a shell or JavaScript
script. GitHub expands `${{ }}` before the shell or the script parser runs, so
an event payload, ref, actor, input, output, secret, variable, or environment
value inside `run` or `actions/github-script` is code, not data.

Template-injection checks that drop findings below a confidence cut-off miss
the same shapes. This rule reports every expression in those script bodies
unless it matches an allowed constant context. It does not rank confidence.

## What it catches

The rule scans `jobs.*.steps` in any `.yml` or `.yaml` file under `.github/workflows/`, including nested directories, and
`runs.steps` in composite actions (`.github/actions/**/action.{yml,yaml}` whose
`runs.using` is `composite`). Other action kinds, including Docker `args`, are
not script bodies.

It flags `${{ <expr> }}` in:

- a step `run` body
- `with.script` when the step `uses` `actions/github-script` (owner/repo case
  is ignored; a trailing slash is the same action; `actions/github-script/extra`
  is not)

Values already in `env` or in `with` (other than that `script` input) are not
flagged. `if`, `defaults.run`, workflow `env`, job `env`, and reusable-workflow
`with` are not script bodies. The fix for everything else is to pass the value
through `env`, where the shell or JavaScript reads it as data.

If a selected workflow or composite-action file cannot be read, including
because it contains invalid UTF-8, the rule cannot inspect its scripts. That
input follows `options.unanalyzable`: `report` (the default) emits a failing
diagnostic, `advise` emits non-failing advice, and `ignore` omits the
uncertainty. Restore readable text or correct the file encoding so the rule can
inspect the scripts. For invalid UTF-8, the diagnostic points to the first
invalid byte's line; other read failures use line 1.

Invalid YAML remains a definite finding under every unanalyzable policy.
Anchors, aliases, and flow-style steps that the line scan cannot align with the
parsed script remain definite unanalyzable findings under every policy.
Expressions split across lines also remain definite findings for the same
reason. Rewrite these shapes as ordinary block-style `run` or `with.script`
bodies; changing `options.unanalyzable` does not suppress them.

## Valid example

Constant contexts may stay inline. Untrusted values go through `env`.

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - env:
          TITLE: ${{ github.event.pull_request.title }}
        run: echo "$TITLE"
      - run: echo "${{ github.sha }}"
      - uses: actions/github-script@v7
        env:
          ACTOR: ${{ github.actor }}
        with:
          script: return process.env.ACTOR
```

A composite action passes `inputs` the same way:

```yaml
runs:
  using: composite
  steps:
    - shell: bash
      env:
        NAME: ${{ inputs.name }}
      run: echo "$NAME"
```

## Counterexample

This `run` and this `actions/github-script` body expand attacker-controlled
text before the script parser runs:

```yaml
- run: echo "${{ github.event.head_commit.message }}"
- uses: actions/github-script@v7
  with:
    script: |
      return "${{ github.event.issue.title }}"
```

## Related rules

[`github-actions-pinned-hash`](github-actions-pinned-hash.md) pins action code.
[`github-actions-job-timeouts`](github-actions-job-timeouts.md) and
[`github-actions-step-timeouts`](github-actions-step-timeouts.md) bound runtime.
[`github-actions-download-integrity`](github-actions-download-integrity.md)
flags unverified `curl` and `wget` downloads. This rule only judges expressions
inside script bodies.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-script-expressions.md).
