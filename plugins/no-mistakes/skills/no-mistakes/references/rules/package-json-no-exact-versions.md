# `package-json-no-exact-versions`

## Why and when

Use this opt-in rule when dependencies should use semver ranges so compatible
updates can be selected by the package manager. Exact pins freeze one version
and tend to return after a cleanup unless a check rejects them.

The rule is off by default. It is intentionally separate from
`package-json-registry-only`: registry-only checks where a specifier resolves
from, while this rule checks whether a registry-version specifier is an exact
pin or a range.

## Configuration

```yaml
rules:
  - rule: package-json-no-exact-versions
    scope: repository
    options:
      allowedPackages:
        - manifest: packages/no-mistakes/package.json
          packages:
            - no-mistakes-linux-x64-gnu
      excludePaths:
        - test-cases/**
        - evals/workspaces/**
```

### Options and defaults

| Option | Type | Meaning |
| --- | --- | --- |
| `allowedPackages` | `Array<{ manifest: string, packages: string[] }>` (default `[]`) | Exact package names allowed in one repository-relative `package.json`. Use this for platform packages whose version must match the parent package version. Every entry must name a `package.json` and at least one non-empty package name; duplicate normalized manifests are rejected. |
| `excludePaths` | `string[]` (default `[]`) | Repository-relative globs excluded before scanning, for test fixtures and eval workspaces. Empty or invalid globs stop the run. |
| `unanalyzable` | `report \| advise \| ignore` (default `report`) | Shared policy for a selected manifest that cannot be read or parsed. |

The rule also honors the standard rule `projects`, `include`, and `exclude`
selectors. Use `excludePaths` for rule-specific fixture trees; use the standard
selectors to choose the project or repository scope of an application.

## What it catches

A dependency value is a finding when the whole specifier is an exact npm
semver version:

- `1.2.3`
- `=1.2.3`
- `v1.2.3`
- prereleases such as `1.2.3-beta.1`
- exact npm aliases such as `npm:alias-target@1.2.3` and
  `npm:@scope/alias-target@1.2.3`

These forms pass:

- ranges such as `^1.2.3`, `~1.2.3`, `>=1.2.3 <2.0.0`, `1.2.x`, and `*`
- ranged npm aliases such as `npm:alias-target@^1.2.3`
- `workspace:*`, `workspace:^`, and other `workspace:` specifiers
- `catalog:` specifiers
- `file:` and `link:` specifiers
- non-registry or non-semver specifiers, whose source is the job of
  `package-json-registry-only`

Only `dependencies`, `devDependencies`, `optionalDependencies`, and
`peerDependencies` are checked. GitHub Actions SHAs, `packageManager`, and
pnpm overrides are outside this rule.

## Valid example

```json
// packages/web/package.json
{
  "name": "@app/web",
  "dependencies": {
    "aa-runtime": "^1.2.3",
    "aa-workspace": "workspace:*",
    "aa-catalog": "catalog:"
  },
  "devDependencies": {
    "aa-test": "~1.2.3",
    "aa-local": "file:../aa-local"
  }
}
```

## Counterexample

```json
// packages/web/package.json
{
  "name": "@app/web",
  "dependencies": {
    "aa-runtime": "1.2.3",
    "aa-aliased": "npm:aa-target@1.2.3"
  },
  "devDependencies": {
    "aa-test": "=1.2.3"
  }
}
```

## Fix

Replace the exact version with the range the project intends, usually the
semver-compatible `^x.y.z` form. Keep intentional platform pins in
`allowedPackages` only when they must move exactly with the parent package,
and keep fixture or eval workspaces in `excludePaths`.

## Suppression

Prefer `allowedPackages` or `excludePaths`: they make the exception visible in
configuration. This rule parses `package.json` as strict JSON, so a comment
directive cannot appear in a valid manifest and line directives cannot suppress
exact-version findings. In a readable malformed manifest, the leading file
directive `// no-mistakes-disable-file package-json-no-exact-versions` is
detected before parsing and can suppress the unanalyzable diagnostic.

## Analysis

### Individual files

Although evaluation of one manifest uses only that file, `package.json` is a
repository configuration input. A named-file check therefore cannot select it:
`no-mistakes check --files path/to/package.json` rejects the file and asks for
a full check. Run this rule in a full `check` invocation; it does not consult
sibling manifests or a lockfile once running.

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

A selected `package.json` that cannot be read or parsed produces an
`unanalyzable` diagnostic instead of passing silently. Repair the manifest or
restore read access. `options.unanalyzable` uses the shared analysis policy:
`report` (default) emits a finding, `advise` emits an advisory, and `ignore`
omits the uncertain result. Definite exact-version violations remain findings
under every policy.

CLI: `no-mistakes check --root . --format json`. Node API: `check()`.

## Related rules

- `package-json-registry-only`
- `pnpm-release-age-policy`
- `dependency-license-policy`
