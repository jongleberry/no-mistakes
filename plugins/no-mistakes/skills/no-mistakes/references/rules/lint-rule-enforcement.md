# `lint-rule-enforcement`

## Why and when

This opt-in check verifies that required JavaScript and TypeScript lint rules
are configured at error for every selected file and have no local suppression.
ESLint proof recognizes ESLint directives. Oxlint proof recognizes both ESLint
and Oxlint directives. Legacy ESLint uses ESLint comments. Biome checks
explicit rule levels and matching lint suppressions. For example, a Biome
override that lowers `suspicious/noVar` to a warning fails the check for
matching files. A string quoting a suppression leaves enforcement intact.
Use it when an analyzer depends on a language feature being banned by lint.

```yaml
rules:
  - rule: lint-rule-enforcement
    scope: repository
    include: ["src/**"]
    options:
      linter: oxlint
      configFile: .oxlintrc.json
      requiredRules: [no-var]
```

## What it requires

Run the chosen linter as a blocking check over the same files with the selected
`--config`. Keep its CLI severity flags and ignore settings consistent with
this scope. The analyzer checks the configuration and source directives.

## Options and defaults

All three options in the example are required. The rule has no option defaults.
Set `linter` to `oxlint`, `eslint`, `eslint-legacy` or `biome`, `configFile` to the repository-relative
path, and `requiredRules` to a nonempty list of rule IDs.

The supported static subset is:

- Oxlint JSON/JSONC with literal rule maps, ordered relative extends without
  inherited overrides, and ordered local `files` overrides relative to the
  selected config directory. Top-level `env`, `globals`, `plugins`, `categories`,
  `settings` and `options` do not establish an error on their own. Set the
  required core rule explicitly. Keep `ignorePatterns` and executable
  `jsPlugins` outside the selected config.
  A match in `excludeFiles` skips only that
  override, so the previous severity still applies. A bare `*.ts` matches at
  any depth and `./*.ts` matches only at the config root. Unsupported globs
  leave only the rules set by that override unproven. Split brace patterns
  such as `*.{js,ts}` into separate globs such as `["*.js", "*.ts"]`.
  The finding names the rejected pattern. For literal route folders such as
  `app/(marketing)` or `app/[id]`, move the rule outside the override or use a
  supported pattern that covers the intended files.
  An overridden rule remains unproven for files
  outside that directory. Inheritance is unproven after 128 config visits,
  including repeated paths.
- `eslint-legacy` accepts a literal `.eslintrc`, JSON or YAML rule map with
  optional `root`, `env`, `globals`, `plugins` and ordered `overrides`. Each override selects `files` by
  string or array relative to the config directory.
- `biome` accepts biome.json or biome.jsonc with explicit `linter.rules`
  groups and `overrides[].includes`. Choose `suspicious/noVar`,
  `suspicious/noRedeclare` or `style/useConst` in `requiredRules`.
  For example, `{"linter":{"rules":{"suspicious":{"noVar":"error"}}}}`
  establishes the first rule. Presets alone cannot establish a rule.
- ESLint flat config with a literal default-exported array of objects containing
  `rules`, optional `files`, `name` and literal `languageOptions.globals`. The parser rejects imports,
  spreads, calls, `ignores`, and `extends`. Additional file extensions need
  an extension-selecting pattern such as `src/*.ts`.
- Path-qualified literal file names and simple slash-separated `*` or `**`
  globs with single separators. Config paths and extended files must stay within
  the repository, including parent-relative extends.
- Explicit default-option settings for `no-var`, `no-redeclare`,
  `prefer-const`, `no-extend-native`, `no-proto`, `no-eval`, `no-new-func`,
  `no-with`, and `prefer-object-spread`. Numeric and string error severities
  and single-element severity arrays are accepted. A required rule that has
  options, such as `["error", { "builtinGlobals": false }]`, is unproven, also
  when a later entry sets only its severity. Set it to `error` without options.
  Options on any other rule are fine.
  Unrecognized qualified aliases for these rules leave Oxlint enforcement unproven.

Restore disabled globals in the matching configuration before relying on a
rule. Both linters need `Object` for `prefer-object-spread` and can miss
indirect or qualified `no-eval` violations when `eval`, `globalThis`, `global`
or `window` is off. ESLint also needs `Function` for `no-new-func` and the
corresponding native global for `no-extend-native`. Legacy ESLint can miss
global redeclarations under `no-redeclare`. In flat config, a later matching
entry can restore a global with `"readonly"`.

A finding identifies the source file and line, the lint ID in `target`, and
the lint configuration file in `import`. Unreadable configuration, unknown
settings, ambiguous directives, and fatal source parse errors leave the proof
unavailable. The check is available through the CLI and the async Node check API.

## Valid example

```json
// .oxlintrc.json
{"rules": {"no-var": "error"}}
```

```js
// src/jobs.js
export const ready = true;
```

## Counterexample

```json
// .oxlintrc.json
{"rules": {"no-var": "error"}}
```

```js
// src/jobs.js
/* eslint-disable no-var */
export var ready = true;
```

A warning-level override or a line-level disable also leaves the ban unproven.

## Fix

Enable the required rule at error and remove its lint directives. Rewrite a
`var` declaration as `const` or `let` according to whether it is reassigned.

## Suppression

Suppress the finding with `no-mistakes-disable-file lint-rule-enforcement`,
`no-mistakes-disable-line lint-rule-enforcement`, or
`no-mistakes-disable-next-line lint-rule-enforcement`. Suppressing a diagnostic
does not supply the proof.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

[`forbidden-lint-suppressions`](forbidden-lint-suppressions.md) checks selected
comment directives independently of the effective lint configuration.

The [`vitest-default-excludes`](vitest-default-excludes.md) check consumes
the `no-var` prerequisite for local spreads in JavaScript. Its fallback can
appear on the prerequisite finding as a `lint-prerequisite` cause, with the
dependent rule ID in `callee` and the original exclude array line in `line`.
