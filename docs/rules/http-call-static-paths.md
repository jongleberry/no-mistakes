# `http-call-static-paths`

Configures the path prefixes that select literal HTTP client calls for `http` edges.

## Why and when

Use this rule when callers should connect to backend routes only through literal paths under known prefixes. It does not emit a `check` finding. A dynamic call produces no `http` edge. Empty prefixes leave prefix matching on `route-consistency`'s `backendPrefixes`.

## What it requires

A call is eligible when it is `fetch(literal)`, `fetch(new Request(literal, ...))` (including an unescaped local `const` `Request`), or `<receiver>.<verb>(literal)` for `get`, `post`, `put`, `patch`, `delete`, `head`, or `options`, and the path starts with a resolved prefix. A template literal counts only when it has no interpolations. Any other path is skipped.

When `backendPrefixes` is non-empty, those prefixes replace `route-consistency`'s `backendPrefixes` for this match. When it is empty, the `route-consistency` list is used. If the resolved list is empty, no HTTP calls are extracted.

An eligible call still needs a matching route definition from [`http-route-static-paths`](http-route-static-paths.md), from `route-consistency` when those HTTP route fields are empty, from a Next `route.*` file under `route-consistency`'s `frontendRoot`, or from configured Rust (`tests.rust.packages`), C# (`tests.dotnet.projects`), or opt-in Swift (`tests.swift.packages` with `projects.*.routes`) route definitions. No definition means no `http` edge.

## Valid example

```ts
client.get("/http/users/42");
fetch("/http/users");
```

Both calls have static paths. Only `/http/users/42` matches `/http/users/:id`. The second call needs a registration for `/http/users`.

## Counterexample

```ts
client.get(`/http/users/${id}`);
fetch(url);
```

Neither call has a static path, so neither produces an `http` edge. `check` does not report the call.

A literal path outside every resolved prefix is also skipped.

## Related rules

[`http-route-static-paths`](http-route-static-paths.md) supplies the backend definitions these calls match. [`route-consistency`](route-consistency.md) is the fallback for prefixes, the backend pattern, and the register object, and it still owns `route` edges. Edge kinds are listed in [graph edges](../graph-edges.md).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/http-call-static-paths.md).
