# `file-extension-policy`

## Why and when

Use this rule when a directory has a deliberate language or generated-file
boundary that names alone cannot enforce.

## What it catches

It rejects a configured extension under a matching scope unless the exact path
is allowlisted; TypeScript declaration files are exempt. A configured extension
with more than one dot, such as `.test.js`, matches the end of the file name.
Scope paths collapse
`./`, empty segments, and in-repo `..`, so `./src` is `src`. A leading `/` is
repository-relative (`/src` is `src`). A scope that leaves the repository,
such as `../outside`, is one finding on the config file at line 1
(`../outside: configured root escapes the repository`) and matches no file.

## Valid example

A `.ts` file under a scope banning `.js` and `.jsx` passes.

```ts
// src/app.ts
export const ok = 1;
```

## Related rules

[`banned-paths`](banned-paths.md) bans specific path shapes and
[`banned-renamed-files`](banned-renamed-files.md) bans migration names.

## Counterexample

```js
// src/legacy.js
export const bad = 1;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/file-extension-policy.md).
