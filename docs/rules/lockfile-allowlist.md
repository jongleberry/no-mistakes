# `lockfile-allowlist`

## Why and when

Use this rule when one package-manager lockfile format is the repository
contract and accidental secondary lockfiles would make installs ambiguous.

## What it catches

It reports selected lockfile names not present in the allowlist.

## Valid example

A repository containing only its configured `pnpm-lock.yaml` passes.

```text
pnpm-lock.yaml
```

## Related rules

[`package-json-registry-only`](package-json-registry-only.md) controls package
sources, while [`pnpm-overrides-ban`](pnpm-overrides-ban.md) controls pnpm
resolution overrides.

## Counterexample

```text
package-lock.json
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/lockfile-allowlist.md).
