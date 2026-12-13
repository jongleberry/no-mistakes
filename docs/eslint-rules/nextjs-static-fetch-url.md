# `no-mistakes/nextjs-static-fetch-url`

## Why

Static fetch URLs let route analysis connect a Next.js page to the API endpoint
it reaches.

## Disallowed

```ts
await fetch(`/api/users/${userId}`);
```

## Allowed

```ts
await fetch("/api/users");
await fetch(`/api/users`);
```

## Limits

`function run({ fetch } = globalThis)` is not judged, because the caller can pass a different function. A computed identifier key is not the `fetch` property, including when that identifier is spelled `fetch`: `const fetch = "setTimeout"; const { [fetch]: schedule } = globalThis`. `const request = fetch as typeof fetch` is still `fetch`. `(globalThis as typeof globalThis).fetch`, `globalThis["fetch" as const]`, and `const { fetch: request } = globalThis as typeof globalThis` are still the global `fetch`. `as` and `satisfies` around a string URL keep it static. `import type { fetch }` does not shadow the runtime global `fetch`, and `import type { window }` does not shadow `window.fetch`.

## Related rules

- [`nextjs-static-fetch-method`](nextjs-static-fetch-method.md) requires a
  static HTTP method.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/nextjs-static-fetch-url.md)
