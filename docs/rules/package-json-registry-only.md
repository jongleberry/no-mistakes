# `package-json-registry-only`

## Why and when

Use this rule when package declarations must resolve from approved registries
instead of Git, local paths, or unapproved URLs.

## What it catches

It reports `package.json` dependency fields (`dependencies`, `devDependencies`,
`peerDependencies`, `optionalDependencies`), Bun `package.json` catalog maps
(`catalog`, `catalogs`, `workspaces.catalog`, `workspaces.catalogs`), and
configured `pnpm-lock.yaml` lockfile sources that do not match the configured
registry policy (`options.lockfile` parses `pnpm-lock.yaml` only).

## Valid example

A dependency under `packages/` that resolves from the npm registry passes.

```json
// packages/web/package.json
{ "name": "@app/web", "version": "1.0.0", "dependencies": { "left-pad": "^1.3.0" } }
```

## Counterexample

`file:`, `link:`, `git+https:`, and direct tarball-style specifiers are findings.

```json
// packages/web/package.json
{ "name": "@app/web", "version": "1.0.0", "dependencies": { "left-pad": "file:../vendor/left-pad" } }
```

## Related rules

[`lockfile-allowlist`](lockfile-allowlist.md) limits lockfile formats and
[`pnpm-release-age-policy`](pnpm-release-age-policy.md) governs pnpm policy.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/package-json-registry-only.md).
