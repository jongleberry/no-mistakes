# `dependency-license-policy`

## Why and when

Evaluates a local dependency license report (`pnpm licenses list --json` by
default, or `npm-query`, `yarn-table`, or `cyclonedx` via `inputFormat`)
against denied SPDX license IDs and prefixes, caller-supplied license aliases,
and reasoned exceptions, with no network lookups. Lockfiles alone cannot
establish license metadata, so select a report format adapter rather than a
lockfile. Enable it when repositories must enforce dependency license policies
in CI without maintaining bespoke audit scripts.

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
      exactExceptionRequirements: true
      allowDeprecatedLicenseIds: false
      rejectCustomLicenseReferences: false
      reportStaleExceptions: true
```

### Options and defaults

| Option | Type | Meaning |
| --- | --- | --- |
| `inputPath` | `string` (required) | Path to the local dependency license report file (resolved relative to `--root` when not absolute) read through `SourceStore` with no network lookups. |
| `inputFormat` | `"pnpm" \| "npm-query" \| "yarn-table" \| "cyclonedx"` (default `"pnpm"`) | Format adapter for `inputPath`: `pnpm` parses `pnpm licenses list --json`; `npm-query` parses `npm query ':not(:root)'`; `yarn-table` parses `yarn licenses list --json` NDJSON; `cyclonedx` parses CycloneDX JSON (`bomFormat: "CycloneDX"`). |
| `deniedLicenseIds` | `string[]` (default `[]`) | Exact license IDs to deny (case-insensitive), such as `UNLICENSED`, `Unknown`, or `""` (empty string). |
| `deniedLicensePrefixes` | `string[]` (default `[]`) | Non-blank SPDX license ID prefixes to deny (case-insensitive), such as `GPL`, `AGPL`, `LGPL`, `EPL`, `CDDL`, `SSPL`, `BUSL`, or `MPL`. |
| `licenseAliases` | `Record<string, string>` (default `{}`) | Maps non-SPDX license strings to valid SPDX expressions/IDs (or a configured `deniedLicenseIds` entry) before evaluation. |
| `exceptions` | `Array<{ license: string, packages?: string[], reason: string }>` (default `[]`) | Allows a license globally (when `packages` is omitted) or for an exact list of package names. `reason` is required and must be non-empty. |
| `exactExceptionRequirements` | `boolean` (default `false`) | Match exceptions against the full parsed SPDX term including `+` or `WITH`. Denials still match the base ID. |
| `allowDeprecatedLicenseIds` | `boolean` (default `false`) | Accept deprecated SPDX IDs and GNU postfix `+` in expressions and alias targets. |
| `rejectCustomLicenseReferences` | `boolean` (default `false`) | Reports custom SPDX license and addition references in any branch after aliasing. |
| `reportStaleExceptions` | `boolean` (default `true`) | Reports configured `exceptions` entries that match no package in `inputPath`. |

The shared `options.unanalyzable` (`report` | `advise` | `ignore`, default
`report`) setting controls diagnostics when `inputPath` is missing, unreadable,
or contains malformed JSON (including `pnpm` error JSON objects).

## What it catches

- Applies `licenseAliases`, then parses the resulting license string with the
  `spdx` crate. Set `allowDeprecatedLicenseIds: true` to parse deprecated
  identifiers and legacy GNU forms such as `GPL-3.0+` in reports and alias
  targets. Denied IDs treat `GPL-3.0+` and `GPL-3.0-or-later` as equivalent.
  Denied prefixes apply to the parsed license term.
- Set `exactExceptionRequirements: true` to require exceptions to include
  the reported spelling, including `+` and `WITH` modifiers. For example, denying and then exempting `MPL-2.0`
  still blocks `MPL-2.0+` and `MPL-2.0 WITH Classpath-exception-2.0`.
  By default a base license exception covers modified terms too.
- Evaluates SPDX `OR` as allowed when at least one branch is allowed, and `AND`
  as requiring every branch to be allowed.
- By default, parsed licenses outside the deny lists pass. Set
  `rejectCustomLicenseReferences: true` to report any expression containing
  `LicenseRef-…` or `AdditionRef-…` (including document-qualified references)
  after aliasing, even when another
  branch is allowed (for example, `LicenseRef-acme OR MIT`). To waive the finding,
  add an exception for the entire original or aliased expression.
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
  - `pnpm` (default): `pnpm licenses list --recursive --json > licenses.json`
  - `npm-query`: `npm query ':not(:root)' > licenses.json`
  - `yarn-table`: `yarn licenses list --json --no-progress > licenses.ndjson`
  - `cyclonedx`: `npm sbom --sbom-format cyclonedx > bom.json` (or
    `@cyclonedx/yarn-plugin-cyclonedx` / `syft . -o cyclonedx-json=bom.json` for Bun)

## Suppression

Prefer explicit reasoned entries in `options.exceptions` over inline comments.
Like every `no-mistakes` rule, `dependency-license-policy` also honors
`no-mistakes-disable-file dependency-license-policy` (and
`no-mistakes-disable-line` / `no-mistakes-disable-next-line` where comments are
present in the input file).

CLI: `no-mistakes check --root . --format json`. Node API: `check()`.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

- `lockfile-allowlist`
- `pnpm-release-age-policy`
- `package-json-registry-only`
