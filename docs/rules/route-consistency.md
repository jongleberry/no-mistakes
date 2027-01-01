# `route-consistency`

Configures which files become `route` edges: a frontend reference to a backend route definition, a project server route, a generated Next.js metadata route, or a page file under `frontendRoot`.

## Why and when

Use this rule when graph queries should connect a literal route reference to the file that defines that route. It does not emit a `check` finding. Empty options, aside from discovered project server routes and generated Next.js metadata routes, produce no route edges.

## What it requires

Route edges are collected only when at least one of these is true: the project has server-route globs or generated Next.js metadata routes, both `backendPattern` and `backendRegisterObject` are non-empty, `frontendRoot` is non-empty, or configured Rust packages (`tests.rust.packages`) / C# projects (`tests.dotnet.projects`) are combined with `backendPrefixes`, `backendExactPaths`, or `scanPatterns`. Backend definitions come from files matching `backendPattern` that register a literal path on `backendRegisterObject` or a static key in `<backendRegisterObject>.serve({ routes: { ... } })` (such as `Bun.serve({ routes })`). Project server routes also recognize `Bun.serve({ routes })` and Next.js App Router metadata files. An invalid `backendPattern` contributes no backend definitions. `frontendRoot` adds page files under that directory. Configured Rust (`tests.rust.packages`), C# (`tests.dotnet.projects`), and opt-in Swift (`tests.swift.packages` with `projects.*.routes`) route definitions also participate in `route` edge matching with normalized parameter segments (`{id}`, `<id>`, `:id`). Configured rewrites add virtual definitions for those same patterns.

`scanPatterns` selects the files whose route references are walked. When `backendPrefixes` or `backendExactPaths` is non-empty and `frontendRoot` is empty, a referenced pattern is kept only when it starts with a prefix or equals an exact path. With `frontendRoot` set, that filter does not drop references.

`http-route-static-paths` and `http-call-static-paths` do not replace these fields for `route` edges. They override the same names only while HTTP edges are built.

The configured name also selects a parameter when a same-file call to a
function declaration or a method on `this` passes an Express app in that
position. For example, with a default import from `express`,
`const api = express(); install(api)` makes `app.get("/items", handler)` in
`function install(app)` count. Passing the factory result directly also works.
A type annotation alone, an imported installer or a nested parameter that
shadows `app` supplies no such evidence.

## Valid example

The register object and the reference both use the same literal path.

```ts
app.get("/api/users/:id", handler);
```

```tsx
const router = useRouter();
router.push("/api/users/42");
```

`router` must be the `useRouter()` binding. An `<a href="/api/users/42">` literal is also a reference. With `backendPrefixes: ["/api/"]` and an empty `frontendRoot`, `/api/users/42` is kept and can match `/api/users/:id`.

## Counterexample

A computed path is not a route definition and not a route reference, so the graph records no `route` edge.

```ts
app.get(path, handler);
```

```tsx
const router = useRouter();
router.push("/api/" + id);
```

A prefix filter with an empty `frontendRoot` also drops a literal reference that matches neither `backendPrefixes` nor `backendExactPaths`.

## Related rules

[`http-route-static-paths`](http-route-static-paths.md) and [`http-call-static-paths`](http-call-static-paths.md) configure `http` edges and override this rule's backend pattern, register object, and prefixes only for that extraction. Edge kinds are listed in [graph edges](../graph-edges.md).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/route-consistency.md).
