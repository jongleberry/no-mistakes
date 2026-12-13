# `package-json-required-fields`

## Why and when

Use this rule when publishable or workspace packages need a common manifest
shape that package-manager defaults do not guarantee.

## What it requires

It reports selected `package.json` files missing a required field or whose
configured field has the wrong value shape.

## Valid example

A selected manifest containing each required field with the configured shape
passes. `mainWhenFileExists` is checked only when that sibling file exists, so
this example omits `index.mts`.

```json
// package.json
{
  "name": "@app/web",
  "version": "1.0.0",
  "private": true,
  "type": "module",
  "license": "UNLICENSED"
}
```

## Counterexample

An unscoped name that is not in `unscopedNameExceptions` is a finding, and so
are missing `private`, `type`, and `license`. `foo` is not the `web` exception.

```json
// package.json
{ "name": "foo" }
```

## Related rules

[`package-json-workspace-coverage`](package-json-workspace-coverage.md)
checks directory membership rather than field shape.

Unused `unscopedNameExceptions` entries produce `unused-allow-entry` advisories by default
when the complete relevant file scope was successfully checked. Remove stale
entries. Every overlapping exception that suppresses a raw finding is used;
matching text that would not violate the rule does not use an exception.
Partial scopes and failed reads or parses do not prove an entry stale.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/package-json-required-fields.md).
