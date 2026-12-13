# `no-mistakes/no-global-fetch-outside-helper`

## Why

Centralizing global `fetch` in a configured helper keeps transport policy,
authentication, retries, and static route analysis in one reviewable place.

## Disallowed

```ts
// web/app/users/page.tsx
await fetch("/api/users");
```

## Allowed

```ts
// web/lib/api/users.ts
export const listUsers = () => fetch("/api/users");
```

## Limits

`function run({ fetch } = globalThis)` is not judged, because the caller can pass a different function. `.apply` with a non-literal argument list is not rewritten. A static computed key such as `globalThis["fetch" as const]`, `fetch["call" as const]`, or `const { ["fetch" as const]: fetchAlias } = globalThis` is still `fetch`. A cast around an immediately invoked function that assigns `fetch` does not hide the later call. A computed identifier key is not the `fetch` property:

```js
const fetch = "setTimeout";
const { [fetch]: schedule } = globalThis;
schedule(handler, 0);
```

## Related rules

- [`no-banned-import-outside-allowed-paths`](no-banned-import-outside-allowed-paths.md)
  applies the same policy to configured imports.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-global-fetch-outside-helper.md)
