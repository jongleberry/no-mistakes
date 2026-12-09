# `dependency-license-policy`

## Why and when

Evaluates a local `pnpm licenses list --json` report against denied SPDX
license IDs and prefixes, caller-supplied license aliases, and reasoned
exceptions, with no network lookups. Enable it when repositories must enforce
dependency license policies in CI without maintaining bespoke audit scripts.

## Configuration

The rule is opt-in (off by default) and configured under `rules:` in
`.no-mistakes.yml`:

```yaml
rules:
  - rule: dependency-license-policy
    scope: repository
    options:
      inputPath: licenses.json
      deniedLicenseIds:
        - UNLICENSED
        - Unknown
        - ""
      deniedLicensePrefixes:
        - GPL
        - AGPL
        - LGPL
        - EPL
        - CDDL
        - SSPL
        - BUSL
        - MPL
      licenseAliases:
        "Apache 2.0": Apache-2.0
      exceptions:
        - license: MPL-2.0
          packages:
            - my-cli-tool
          reason: File-level copyleft approved for build-time CLI usage
      reportStaleExceptions: true
```

### Options

| Option                  | Type                                                                             | Meaning                                                                                                                                                         |
| ----------------------- | -------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `inputPath`             | `string` (required)                                                              | Path to the local `pnpm licenses list --json` output file (resolved relative to `--root` when not absolute) read through `SourceStore` with no network lookups. |
| `deniedLicenseIds`      | `string[]` (default `[]`)                                                        | Exact license IDs to deny (case-insensitive), such as `UNLICENSED`, `Unknown`, or `""` (empty string).                                                          |
| `deniedLicensePrefixes` | `string[]` (default `[]`)                                                        | Non-blank SPDX license ID prefixes to deny (case-insensitive), such as `GPL`, `AGPL`, `LGPL`, `EPL`, `CDDL`, `SSPL`, `BUSL`, or `MPL`.                          |
| `licenseAliases`        | `Record<string, string>` (default `{}`)                                          | Maps non-SPDX license strings to valid SPDX expressions/IDs (or a configured `deniedLicenseIds` entry) before evaluation.                                       |
| `exceptions`            | `Array<{ license: string, packages?: string[], reason: string }>` (default `[]`) | Allows a license globally (when `packages` is omitted) or for an exact list of package names. `reason` is required and must be non-empty.                       |
| `reportStaleExceptions` | `boolean` (default `true`)                                                       | Reports configured `exceptions` entries that match no package in `inputPath`.                                                                                   |

The shared `options.unanalyzable` (`report` | `advise` | `ignore`, default
`report`) setting controls diagnostics when `inputPath` is missing, unreadable,
or contains malformed JSON (including `pnpm` error JSON objects).

## What it catches

- Applies `licenseAliases`, then parses the resulting license string with the
  `spdx` crate (`spdx::Expression::parse`).
- Evaluates SPDX `OR` as allowed when at least one branch is allowed, and `AND`
  as requiring every branch to be allowed.
- Any parsed license not matched by `deniedLicenseIds` or
  `deniedLicensePrefixes` passes.
- Any non-SPDX/unparsed license or license that is still `Unknown` or blank
  after aliasing is reported unless matched by an explicit entry in
  `exceptions`.
- Tracks which `exceptions` entries were needed and reports unused entries when
  `reportStaleExceptions` is `true` (and `inputPath` was successfully parsed).

## Counterexample

```json
// licenses.json
{
  "(MIT AND GPL-3.0-only)": [
    {
      "name": "copyleft-dep",
      "versions": ["1.0.0"],
      "license": "(MIT AND GPL-3.0-only)"
    }
  ],
  "Unknown": [
    {
      "name": "mystery-pkg",
      "versions": ["2.0.0"],
      "license": "Unknown"
    }
  ]
}
```

## Valid example

```json
// licenses.json
{
  "MIT": [
    {
      "name": "safe-mit",
      "versions": ["1.2.3"],
      "license": "MIT"
    }
  ],
  "(MIT OR GPL-3.0-only)": [
    {
      "name": "dual-licensed-pkg",
      "versions": ["2.0.0"],
      "license": "(MIT OR GPL-3.0-only)"
    }
  ],
  "Apache 2.0": [
    {
      "name": "aliased-pkg",
      "versions": ["0.9.0"],
      "license": "Apache 2.0"
    }
  ],
  "MPL-2.0": [
    {
      "name": "my-cli-tool",
      "versions": ["1.0.0"],
      "license": "MPL-2.0"
    }
  ]
}
```

## Fix

- Replace dependencies with denied licenses, or choose an allowed dual-license
  alternative.
- Map non-SPDX license strings (such as `"Apache 2.0"`) to their canonical SPDX
  expression in `licenseAliases`.
- Add a global or package-scoped entry in `exceptions` with a clear `reason`
  when a specific license is approved.
- Remove stale entries from `exceptions` once the excepted package is upgraded
  or removed.
- Generate the input file in CI before running `no-mistakes check`:
  `pnpm licenses list --recursive --json > licenses.json` (use `--recursive`
  to cover all workspace projects).

## Suppression

Prefer explicit reasoned entries in `options.exceptions` over inline comments.
Like every `no-mistakes` rule, `dependency-license-policy` also honors
`no-mistakes-disable-file dependency-license-policy` (and
`no-mistakes-disable-line` / `no-mistakes-disable-next-line` where comments are
present in the input file).

CLI: `no-mistakes check --root . --format json`. Node API: `check()`.

## Related rules

- `lockfile-allowlist`
- `pnpm-release-age-policy`
- `package-json-registry-only`
