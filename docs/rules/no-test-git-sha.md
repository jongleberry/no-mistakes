# `no-test-git-sha`

## Why and when

Enable this rule when test fixtures must not embed a historical Git revision.
Exact revisions make tests depend on unrelated repository history.

## What it catches

The rule reports each 40-character hexadecimal literal in the selected,
Git-visible file inventory. `include` and `exclude` use the common rule-path
selection fields. `options.allowedContexts` is a list of regular expressions
matched against a source line; it explicitly permits generated-ref or
shape-only assertions.

## Valid example

```ts
expect(makeSyntheticSha()).toMatch(/^[0-9a-f]{40}$/)
```

## Counterexample

```ts
expect(ref).toBe('0123456789abcdef0123456789abcdef01234567')
```

## Related rules

[`test-no-dependency-pins`](test-no-dependency-pins.md) similarly prevents
tests from asserting volatile external version pins.

Unused `allowedContexts` entries produce `unused-allow-entry` advisories by default
when the complete relevant file scope was successfully checked. Remove stale
entries. Every overlapping exception that suppresses a raw finding is used;
matching text that would not violate the rule does not use an exception.
Partial scopes and failed reads or parses do not prove an entry stale.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-test-git-sha.md).
