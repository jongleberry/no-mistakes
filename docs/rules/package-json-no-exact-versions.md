# `package-json-no-exact-versions`

## Why and when

Use this opt-in rule when dependencies should use semver ranges so compatible
updates can be selected by the package manager. Exact pins freeze one version
and tend to return after a cleanup unless a check rejects them.

## What it catches

It reports exact versions in `dependencies`, `devDependencies`,
`optionalDependencies`, and `peerDependencies` of selected `package.json`
files: `x.y.z`, `=x.y.z`, `vx.y.z`, prereleases, and exact npm aliases such as
`npm:name@1.2.3`.

Ranges, `workspace:`, `catalog:`, `file:`, and `link:` specifiers pass. The
rule does not read GitHub Actions pins, `packageManager`, or pnpm overrides.
Platform packages that must stay aligned can be excepted per manifest, and
fixture or eval workspaces can be excluded by path.

## Valid example

```json
// packages/web/package.json
{ "name": "@app/web", "dependencies": { "aa-runtime": "^1.2.3" } }
```

## Counterexample

```json
// packages/web/package.json
{ "name": "@app/web", "dependencies": { "aa-runtime": "1.2.3" } }
```

## Related rules

[`package-json-registry-only`](package-json-registry-only.md) checks where a
specifier resolves from, not whether it is a range.

Configuration, options, fix steps, suppression syntax, file-selection behavior,
and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/package-json-no-exact-versions.md).
