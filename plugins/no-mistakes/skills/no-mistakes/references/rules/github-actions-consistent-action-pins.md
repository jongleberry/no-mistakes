# `github-actions-consistent-action-pins`

## Why and when

Use this rule when a repository pins GitHub Actions to 40-character commit SHAs
and needs every workflow and composite action to stay on the same SHA for each
action. Automated update batches such as Dependabot groups can leave one action
split across multiple SHAs with `# vN` comments, causing inconsistent CI
behavior across workflows until fixed by hand.

## What it catches

The rule parses `.github/workflows/**` (`.yml` and `.yaml`) and
`.github/actions/**/action.{yml,yaml}` through the shared YAML workflow parser
and collects every `uses: owner/repo[/path]@<40-char-sha>` reference across
workflow jobs, steps, `parallel` steps, and composite action `runs.steps`.
When jobs share steps through YAML aliases, each authored `uses:` declaration
counts once. Findings point to that declaration so reusing steps cannot change
the recommended SHA.

Local action references (`./`, `../`), `docker://` references, and non-SHA refs
(tags or branches) are excluded.

When any `owner/repo[/path]` is pinned to more than one commit SHA across the
selected files, the rule excludes suppressed pins before choosing the
recommended target SHA—preferring the unsuppressed pin with the highest `# vN`
version comment, then the most frequent SHA, then the earliest pin location—and
reports every unsuppressed pin that differs from that target SHA. Each finding
names the action, the recommended target SHA and why it was chosen, and every
file, line, and SHA where the action appears.

## Options and defaults

```yaml
rules:
  - rule: github-actions-consistent-action-pins
    scope: repository
```

- `excludePaths` skips matching workflow and composite action files before
  comparing pins. Each entry must be a valid glob. Defaults to `[]`.
- `unanalyzable` inherits the repository `unanalyzable` policy (`report`,
  `advise`, or `ignore`). Defaults to `report`.

## Valid example

Both the workflow and the composite action pin `actions/setup-node` to the same
commit SHA, while local and `docker://` references are ignored:

```yaml
# .github/workflows/ci.yml
name: CI
on: [push]
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/setup-node@2222222222222222222222222222222222222222 # v4
      - uses: ./.github/actions/setup-env
      - uses: docker://alpine:3.20
```

```yaml
# .github/actions/setup-env/action.yml
name: Setup Env
runs:
  using: composite
  steps:
    - uses: actions/setup-node@2222222222222222222222222222222222222222 # v4
```

## Counterexample

The workflow pins `actions/setup-node` to `# v4`, while the composite action
still pins it to an older `# v3` SHA. The rule reports the composite action pin
and recommends standardizing on the `# v4` SHA:

```yaml
# .github/workflows/ci.yml
name: CI
on: [push]
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/setup-node@2222222222222222222222222222222222222222 # v4
```

```yaml
# .github/actions/setup-env/action.yml
name: Setup Env
runs:
  using: composite
  steps:
    - uses: actions/setup-node@1111111111111111111111111111111111111111 # v3
```

## Fix

Update each reported `uses:` line to the recommended SHA (and matching `# vN`
comment) named in the finding so every workflow and composite action pins the
same commit SHA for that action.

To exclude an archived or intentionally isolated workflow from pin comparison,
configure `excludePaths`:

```yaml
rules:
  - rule: github-actions-consistent-action-pins
    scope: repository
    options:
      excludePaths:
        - .github/workflows/legacy-release.yml
```

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` (on the rule, or as a
  repository or CLI default) is not an error: `check` records the warning
  `requested effort low; effective effort max because this rule has no low implementation`
  and runs the rule at `max`.

### Unanalyzable inputs

Selected workflow or composite action files that cannot be read as UTF-8,
cannot be parsed as YAML, or exceed the YAML alias traversal budget produce an
`unanalyzable` diagnostic governed by `options.unanalyzable` (`report` fails by
default, `advise` emits non-failing advice, and `ignore` omits uncertainty).
Definite SHA mismatches across the remaining parseable files remain failures
under every policy.

## Suppression

For shared steps, put the suppression on the original `uses:` declaration or
directly above it. It covers every alias of those steps.

Suppress a single divergent pin inline when the line has no preceding `# vN`
comment:

```yaml
- uses: actions/setup-node@1111111111111111111111111111111111111111 # no-mistakes-disable-line github-actions-consistent-action-pins: legacy runtime
```

To keep a trailing `# vN` version comment intact (for compatibility with
`github-actions-pinned-hash`), place `no-mistakes-disable-next-line` directly
above the `uses:` line:

```yaml
# no-mistakes-disable-next-line github-actions-consistent-action-pins: legacy runtime
- uses: actions/setup-node@1111111111111111111111111111111111111111 # v3
```

To suppress all divergent pins reported in one file, add a leading
`no-mistakes-disable-file` comment:

```yaml
# .github/workflows/archive.yml
# no-mistakes-disable-file github-actions-consistent-action-pins: archived workflow
```

**Scope:** Checks `.yml` and `.yaml` files under `.github/workflows/` and
`.github/actions/**/action.{yml,yaml}` composite action files.

## Related rules

[`github-actions-pinned-hash`](github-actions-pinned-hash.md) requires each
remote action reference to be pinned to a 40-character SHA with a version
comment. [`version-pin-consistency`](version-pin-consistency.md) compares tool
version strings against a canonical manifest file.
