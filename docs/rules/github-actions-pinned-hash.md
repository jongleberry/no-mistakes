# `github-actions-pinned-hash`

## Why and when

Use this rule when CI action code must be reproducible and a reviewer must be
able to identify the version represented by each immutable SHA.

## What it catches

It rejects mutable tag or branch refs, non-40-character refs, and SHA refs
without a version-shaped trailing comment. Local action references are exempt.
A `$/` action or reusable workflow without an explicit ref already uses the
caller’s commit and needs no pin.
Flow mappings, quoted `uses` keys, values on the line after `uses:`, including
a flow mapping that breaks after the key, and YAML aliases are checked the
same way. An alias is judged as the action reference it resolves to. Each YAML
document is walked, so a flow `uses` in a later document is still checked. A
quoted flow scalar folded across lines is reported on the `uses` key line. A
`uses` key nested under `with` or `env` is an action input, not an action
reference, including when that flow mapping continues on the next line. Every
`uses` on one physical line is checked. A `|` or `>` script is not an action
reference; the following line of a block `uses` is. A `uses` field under
`strategy.matrix`, including a flow `include` entry, is not an action reference.

Jobs can share an anchored `steps` list. The rule checks each occurrence and
reports when nested aliases expand beyond the file's traversal budget.

The rule also checks `uses:` inside `parallel` steps. This tagged action
produces a finding on the nested `uses:` line.

```yaml
steps:
  - parallel:
      - uses: actions/checkout@v6
      - run: echo complete
```

## Valid example

The two `uses:` lines below are valid because each has a full SHA and a
version comment.

```yaml
- uses: actions/checkout@de0fac2e4500dabe0009e67214ff5f5447ce83dd # v6.0.2
- uses: dtolnay/rust-toolchain@e2a55d2ffb04f378e9626c28d38b36d230d1e12f # 2026.10.09
  with:
    toolchain: stable
```

With `images: true`, this service image passes because it has a full digest.
The digest below is illustrative.

```yaml
jobs:
  verify:
    services:
      database:
        image: example.invalid/team/database@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
```

## Counterexample

```yaml
- uses: actions/checkout@v6.0.2         # tag — fails
- uses: dtolnay/rust-toolchain@stable   # branch — fails
- uses: actions/checkout@de0fac2e45...  # SHA but no version comment — fails
- uses: actions/checkout@de0fac2e45...  # main  # comment not a version — fails
```

With `images: true`, the tag-only job container and service image both fail.

```yaml
jobs:
  verify:
    container: example.invalid/team/tools:latest
    services:
      database:
        image: postgres:16
```

## Related rules

[`github-actions-action-timeout-pair`](github-actions-action-timeout-pair.md)
and [`github-actions-job-timeouts`](github-actions-job-timeouts.md) enforce
the other per-step and per-job workflow contracts.
[`github-actions-action-input-policy`](github-actions-action-input-policy.md)
requires or bans `with:` inputs for each configured action family.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-pinned-hash.md).
