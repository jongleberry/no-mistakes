# `lint-rule-enforcement`

An unsupported override pattern leaves the rules it sets unproven. The finding
names the pattern so a route group like `app/(marketing)/**` can be distinguished
from a brace expansion like `*.{js,ts}`.

## Why and when

This opt-in check verifies that required JavaScript and TypeScript lint rules
are configured at error for every selected file and have no local suppression.
ESLint proof recognizes ESLint directives. Oxlint proof recognizes both ESLint
and Oxlint directives. Legacy ESLint uses ESLint comments. Biome checks
explicit rule levels and matching lint suppressions. For example, a Biome
override that lowers `suspicious/noVar` to a warning fails the check for
matching files. A string quoting a suppression leaves enforcement intact.
Use it when an analyzer depends on a language feature being banned by lint.

## What it requires

Run the chosen linter as a blocking check over the same files with the selected
`--config`. Keep its CLI severity flags and ignore settings consistent with
this scope. The analyzer checks the configuration and source directives.

Oxlint environment declarations, globals and built-in plugin lists preserve
an explicit core rule error. Legacy ESLint also permits environment declarations
and globals, and flat ESLint permits literal globals under `languageOptions`.
A global set to `"off"` can hide violations even at error severity. For example,
disabling `Function` hides `new Function("x")` from ESLint's `no-new-func`.
Oxlint still reports it. Both linters miss `Object.assign({}, source)` under
`prefer-object-spread` when `Object` is off. Unrelated rules such as `no-var`
remain provable.

An ignore pattern can remove the file from lint coverage, so the check leaves
enforcement unproven when it encounters one.

## Valid example

```json
// .oxlintrc.json
{"env": {"node": true}, "rules": {"no-var": "error"}}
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

## Related rules

[`forbidden-lint-suppressions`](forbidden-lint-suppressions.md) checks selected
comment directives independently of the effective lint configuration.

The [`vitest-default-excludes`](vitest-default-excludes.md) check consumes
the `no-var` prerequisite for local spreads in JavaScript. Its fallback can
appear on the prerequisite finding as a `lint-prerequisite` cause, with the
dependent rule ID in `callee` and the original exclude array line in `line`.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/lint-rule-enforcement.md).
