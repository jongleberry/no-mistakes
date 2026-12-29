# `http-route-static-paths`

Configures the backend files and register object used to build `http` edges.

## Why and when

Use this rule when HTTP call edges should bind to a different route module than the one `route-consistency` uses for `route` edges. It does not emit a `check` finding. Empty options leave HTTP route extraction on the `route-consistency` backend fields.

## What it requires

When `backendPattern` and `registerObject` are both non-empty, HTTP route extraction uses those values instead of `route-consistency`'s `backendPattern` and `backendRegisterObject`. If either field is empty, HTTP extraction keeps the `route-consistency` value for that field. An invalid glob installs no extractor from this rule.

Definitions are literal verb registrations on `registerObject`, or static keys
in `<registerObject>.serve({ routes: { ... } })` (such as `Bun.serve({ routes })`
with `registerObject: Bun`), in files that match the glob — the same shape
`route-consistency` reads. A non-literal path contributes no definition. Next
`route.ts` handlers are still taken from `route-consistency`'s `frontendRoot`
when that field is set. `route` edges ignore this rule and keep reading `route-consistency`. Configured Rust (`tests.rust.packages`), C# (`tests.dotnet.projects`), and Swift (`tests.swift.packages`) HTTP clients also match these TS/JS route definitions across languages with normalized route parameters.

The configured name also selects a parameter when a same-file call to a
function declaration or a method on `this` passes an Express app in that
position. For example, with a default import from `express`,
`const api = express(); install(api)` makes `app.get("/items", handler)` in
`function install(app)` count. Passing the factory result directly also works.
A type annotation alone, an imported installer or a nested parameter that
shadows `app` supplies no such evidence.

## Valid example

```ts
httpApp.get("/http/users/:id", handler);
```

With the options above, a literal HTTP call whose path matches `/http/users/:id` can connect to this file. The `route-consistency` register object is left unchanged for `route` edges.

## Counterexample

```ts
httpApp.get(path, handler);
```

The call is not a static registration, so this file contributes no HTTP route definition. Calls that would have matched a literal path produce no `http` edge to it.

## Related rules

[`route-consistency`](route-consistency.md) still owns `route` edges and is the fallback for these two fields. [`http-call-static-paths`](http-call-static-paths.md) chooses which literal client calls become `http` edges. Edge kinds are listed in [graph edges](../graph-edges.md).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/http-route-static-paths.md).
