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
a comment, are allowed.

```ts
// S3-compatible endpoint
const label = "kept for compatibility";
const query = `preserved for backward compatibility ${version}`;
```

## Related rules

- [`no-argv-main-guard`](no-argv-main-guard.md) is another opt-in rule. It uses
  the same directives and does not require a suppression reason.
- [`gh-api-argument-safety`](gh-api-argument-safety.md) documents the same file,
  line, and next-line directives without a reason requirement.
