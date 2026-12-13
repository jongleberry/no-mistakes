# `no-mistakes/nextjs-static-fetch-method`

## Why

Static HTTP methods let route and fetch analysis determine page-to-API
relationships without executing the application.

## Disallowed

```ts
await fetch("/api/users", { method: requestMethod });
await fetch("/api/users", { method: "GET", ...overrides });
await fetch.apply(undefined, args);
```

## Allowed

```ts
await fetch("/api/users", { method: "POST" });
await fetch("/api/users", { method: `POST` });
await fetch("/api/users", { ...overrides, method: "GET" });
```

## Limits

The object property check applies to inline object literals. Pass an inline
object to make the method visible when options are assembled elsewhere.

`function run({ fetch } = globalThis)` is not judged, because the caller can pass a different function. A computed identifier key is not the `fetch` property, including when that identifier is spelled `fetch`: `const fetch = "setTimeout"; const { [fetch]: schedule } = globalThis`. `const request = fetch as typeof fetch` is still `fetch`. `(globalThis as typeof globalThis).fetch` and `const { fetch: request } = globalThis as typeof globalThis` are still the global `fetch`.

## Related rules

- [`nextjs-static-fetch-url`](nextjs-static-fetch-url.md) requires the same
  static shape for URLs.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/nextjs-static-fetch-method.md)
