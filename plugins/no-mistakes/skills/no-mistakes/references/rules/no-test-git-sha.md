# `no-test-git-sha`

```yaml
rules:
  - rule: no-test-git-sha
    scope: repository
    include: ["**/*.test.ts"]
```

## Why and when

Enable this rule when test fixtures must not embed a historical Git revision.
Exact revisions make tests depend on unrelated repository history.

## What it catches

The rule reports each 40-character hexadecimal literal in the selected,
Git-visible file inventory. `include` and `exclude` use the common rule-path
selection fields. `options.allowedContexts` is a list of regular expressions
matched against a source line; it explicitly permits generated-ref or
shape-only assertions.

## Options and defaults

`allowedContexts` defaults to an empty list, so every matching SHA literal is
reported unless an allowed context is deliberately configured.

## Valid example

```ts
// src/ref.test.ts
expect(makeSyntheticSha()).toMatch(/^[0-9a-f]{40}$/)
```

## Counterexample

```ts
// src/ref.test.ts
expect(ref).toBe('0123456789abcdef0123456789abcdef01234567')
```

## Fix

Generate a SHA-shaped fixture or assert the ref's shape. If a whole line is an
intentional generated-ref assertion, configure its narrowly matching pattern:

```yaml
# Partial: in the rule's entry
options:
  allowedContexts: ["makeSyntheticSha\\("]
```

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` (on the rule, or as a repository or CLI default) is not an error: `check` records the warning `requested effort low; effective effort max because this rule has no low implementation` and runs the rule at `max`.

### Unanalyzable inputs

A selected file that cannot be read may embed a Git SHA, so it follows `options.unanalyzable`: `report` (default) fails with `cannot read source`, `advise` lists it as an advisory, and `ignore` omits it. Under `advise` and `ignore`, the file is still recorded as not fully judged, so a disable comment in it is not reported as unused. Files not selected by the rule stay quiet. Literal SHA values in readable test files are ordinary findings.

## Suppression

Use `no-mistakes-disable-next-line no-test-git-sha` for a single documented
exception, or `no-mistakes-disable-file` only for an intentional snapshot.

## Related rules

[`test-no-dependency-pins`](test-no-dependency-pins.md) similarly prevents
tests from asserting volatile external version pins.

Unused `allowedContexts` entries produce `unused-allow-entry` advisories by default
when the complete relevant file scope was successfully checked. Remove stale
entries. Every overlapping exception that suppresses a raw finding is used;
matching text that would not violate the rule does not use an exception.
Partial scopes and failed reads or parses do not prove an entry stale.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

## Invalid UTF-8

Invalid UTF-8 is decoded lossily and scanned, so a violation next to a stray byte is still reported and the file is not reported as unreadable. A file that cannot be read for any other reason follows `options.unanalyzable`.
