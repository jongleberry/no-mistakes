# `no-mistakes/no-comment-phrases`

## Why

A comment that records a path as kept, retained, or preserved for compatibility is
often a tombstone: the old path should have been deleted and its callers
updated. Phrase lists are project policy, so this rule matches only configured
regular expressions. It has no built-in phrases.

## Disallowed

With the compatibility pattern from Options, line and block comments that match
are findings. The same words inside a string or template are not:

```ts
// kept for compatibility
/* preserved for backward compatibility */
// compat helpers we left in place
```

## Allowed

Descriptions that do not match the configured expression, and text that is not
a comment, are allowed. A genuine external protocol constraint stays only with
a suppression whose reason is nonempty when `requireSuppressionReason` is on:

```ts
// S3-compatible endpoint
const label = "kept for compatibility";
const query = `preserved for backward compatibility ${version}`;
// no-mistakes-disable-next-line no-comment-phrases -- external wire protocol still requires this field
// kept for compatibility with the published event schema
```

## Related rules

- [`no-argv-main-guard`](no-argv-main-guard.md) is another opt-in rule. It uses
  the same directives and does not require a suppression reason.
- [`gh-api-argument-safety`](gh-api-argument-safety.md) documents the same file,
  line, and next-line directives without a reason requirement.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-comment-phrases.md)
