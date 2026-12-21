# `package-json-registry-only`

## Why and when

Use this rule when package declarations must resolve from approved registries
instead of Git, local paths, or unapproved URLs.

## What it catches

It reports `package.json` dependency fields (`dependencies`, `devDependencies`,
`peerDependencies`, `optionalDependencies`), Bun `package.json` catalog maps
(`catalog`, `catalogs`, `workspaces.catalog`, `workspaces.catalogs`), and
configured lockfile sources (`pnpm-lock.yaml`, `package-lock.json`,
`npm-shrinkwrap.json`, `yarn.lock` Berry or Classic, and text `bun.lock`) that
do not match the configured registry policy. Binary `bun.lockb` and unsupported
or malformed lockfiles are reported as `unanalyzable` instead of passing.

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
