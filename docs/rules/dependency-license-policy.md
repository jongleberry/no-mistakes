# `dependency-license-policy`

## Why and when

Evaluates a local dependency license report (`pnpm licenses list --json`,
`npm query ':not(:root)'`, `yarn licenses list --json`, or CycloneDX JSON from
`npm sbom`, `@cyclonedx/yarn-plugin-cyclonedx`, or `syft`) against denied SPDX
license IDs and prefixes, caller-supplied license aliases, and reasoned
exceptions, with no network lookups. Lockfiles alone cannot establish license
metadata, so select an explicit report format adapter via `inputFormat`. Enable
it when repositories must enforce dependency license policies in CI without
maintaining bespoke audit scripts.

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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/dependency-license-policy.md).
