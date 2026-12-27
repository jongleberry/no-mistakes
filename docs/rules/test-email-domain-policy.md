<!-- cspell:ignore rediss -->

# `test-email-domain-policy`

Bans configured email domains in selected text files, including test fixtures
and documentation. [File selection](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/crates/no-mistakes/src/codebase/rules/test_email_domain_policy.rs#L78-L101).

Counterexample: a test fixture contains `person@example.com`, even if the
address is URL-encoded as `%40example.com`.

The host in `rediss://account:word@example.com:6380/3` identifies a server.
The rule skips that host and still reports `person@example.com`,
`person%40example.com` and `mailto:person@example.com` on the same line.

## Why and when

Use this rule to keep tracked fixtures and docs from sending mail to real
domains while preserving deterministic, obviously synthetic test addresses.

## What it catches/requires

Configured banned domains must not occur in selected files, including URL- or
HTML-encoded forms, unless an allowed pattern matches.

## Valid example

```text
tests+profile@example.test
```

## Counterexample

```text
owner@example.com
```

## Related rules

[`test-no-dependency-pins`](test-no-dependency-pins.md) prevents brittle test
assertions; [`test-no-unmocked-dynamic-imports`](test-no-unmocked-dynamic-imports.md)
protects test isolation.

Unused `allowedEmailPatterns` entries produce `unused-allow-entry` advisories by default
when the complete relevant file scope was successfully checked. Remove stale
entries. Every overlapping exception that suppresses a raw finding is used;
matching text that would not violate the rule does not use an exception.
Partial scopes and failed reads or parses do not prove an entry stale.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-email-domain-policy.md).
