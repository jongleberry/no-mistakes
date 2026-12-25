# `banned-renamed-files`

## Why and when

Use this rule during a filename migration when the legacy name must not return,
including when source imports have already been updated.

## What it catches

It reports configured legacy basenames in their selected scope, with optional
compound-extension and regular-expression matching. An entry with no extension
list, its own or rule-wide, matches the basename with any extension or none.

## Valid example

A file uses the replacement name rather than the banned legacy basename.

```ts
// proxy.ts
export const proxy = true;
```

## Counterexample

```ts
// middleware.ts
export const middleware = true;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/banned-renamed-files.md).
