# `github-actions-checkout-credentials`

## Why and when

Use this rule when a workflow checks out a repository with `actions/checkout`.
The action persists the job `GITHUB_TOKEN` in the git credential store unless
`with.persist-credentials` is `false`. A later step can then push, publish, or
call the GitHub API with that token. The default is to persist credentials, so
an omitted input is not safe when the token can write.

The rule reports persisted credentials under declared write-capable bounds,
pull-request head checkouts in trusted `pull_request_target` workflows, and
inputs it cannot analyze.
Action files that cannot grant a token are skipped.

## What it catches

The rule scans `jobs.*.steps` in `.github/workflows/*.{yml,yaml}`. A file in
a subdirectory of `.github/workflows/` is not a workflow GitHub runs, so it
is ignored. The rule excludes files under `.github/actions/` before reading
their contents. Those files have no job permissions of their own. [Workflow selection](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/crates/no-mistakes/src/codebase/rules/github_actions_checkout_credentials/diagnostics.rs#L58-L63).

Only actual `actions/checkout` steps are judged: a valid `pull_request_target`
workflow without a checkout produces no finding. It reports a credential-
persistence finding when both are true:

- `with.persist-credentials` is omitted or a literal true (`true` or the
  string `true` in any letter case). A null value is unanalyzable. YAML treats
  `true` and `false` (any letter case) as booleans. The strings `yes`, `no`,
  `on`, and `off` are not booleans here, so they are not proof of false.
- The selected declared permission bound may allow `GITHUB_TOKEN` writes.

The bound is the job `permissions` block when that key is present. A job
block replaces the workflow block; it does not merge with it. Otherwise the
workflow `permissions` block is used. A missing workflow-level block is not
unknown when the checkout job declares its own permissions, including in a
reusable workflow. `write-all` counts as write. A scope
counts when its value is the string `write` (surrounding spaces ignored). The
write scopes are `actions`, `artifact-metadata`, `attestations`, `checks`,
`code-quality`, `contents`, `copilot-requests`, `deployments`, `discussions`,
`issues`, `packages`, `pages`, `pull-requests`, `security-events`, and
`statuses`.

`id-token: write` is the identity token, not a git credential. On its own it
does not count. `vulnerability-alerts: write` is not a valid grant.
Unrecognized scope names are not proof, and they do not hide a known write
next to them. The finding names the first proven write scope in source order.

For the default `GITHUB_TOKEN`, a reusable workflow's literal job or workflow
permissions are a known declared maximum. A caller can lower the token's actual access, but that does not make
the maximum unknown. A write-capable maximum with omitted or literal true
persistence is an ordinary unsafe finding under every policy. A read-only or
empty maximum is safe with literal or omitted persistence and the default
token. Findings describe the declared maximum, not proof of the caller's
actual runtime grant. A null or unsupported permissions value remains unknown.

If `permissions` is absent at both job and workflow levels, the rule does not
guess GitHub's default token,
including for `pull_request_target` and for `workflow_call`, unless
`assumeWriteWhenUnspecified` is true. Without that assumption the permissions
are unanalyzable. Expression-valued or otherwise unknown permissions and
persist inputs, non-null non-mapping `with`, and custom `with.token` use the
shared unanalyzable policy unless persistence is literal false. This includes
`${{ secrets.GITHUB_TOKEN }}`: a custom token cannot establish that a
credential is safe. A null `with` is treated like an omitted `with`.
Invalid YAML also uses that policy and includes the parser error and location.

`persist-credentials: false` clears the credential-persistence risk even when
the token can write; the independent ref check below still applies. The
checkout name is `actions/checkout` with an optional ref and trailing slash.
`actions/checkout/extra`, a local path, and `docker://` are different actions.

## Valid example

Drop the credential when the token can write, or keep the token read-only.

```yaml
permissions:
  contents: read
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          persist-credentials: false
```

A reusable workflow that sets read permissions does not inherit a write token:

```yaml
on: workflow_call
permissions:
  contents: read
jobs:
  build:
    steps:
      - uses: actions/checkout@v4
        with:
          persist-credentials: false
```

## Counterexample

This checkout persists a contents write token because the input is omitted:

```yaml
on: push
permissions:
  contents: write
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
```

This trusted-event checkout is also unsafe despite disabling persistence and
having an empty permission bound:

```yaml
on: pull_request_target
jobs:
  build:
    runs-on: ubuntu-latest
    permissions: {}
    steps:
      - uses: actions/checkout@v4
        with:
          ref: ${{ github.event.pull_request.head.sha }}
          persist-credentials: false
```

## Related rules

[`github-actions-pinned-hash`](github-actions-pinned-hash.md) pins action code.
[`github-actions-script-expressions`](github-actions-script-expressions.md)
rejects untrusted expressions inside scripts.
[`github-actions-download-integrity`](github-actions-download-integrity.md)
flags unverified `curl` and `wget` downloads. This rule only judges persisted
checkout credentials.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/github-actions-checkout-credentials.md).
