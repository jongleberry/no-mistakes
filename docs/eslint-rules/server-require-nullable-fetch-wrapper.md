# `no-mistakes/server-require-nullable-fetch-wrapper`

## Why

Nullable entity getters need one configured wrapper so a missing entity maps to
the same `null` or response behavior in every server handler.

## Fetched path

A file name cannot tell a list getter from a single-entity getter, because one
file often holds both. `getterPathPatterns` judges the path each call fetches:
with `**/things/{}`, `serverApi.get(`/api/v1/things/${id}`)` is reported and
`serverApi.get("/api/v1/things")` is not. A path the file does not spell at all,
including one made only of expressions and slashes such as `` `${base}/${id}` ``,
is reported as unanalyzable instead of passing. A partly spelled path is judged
as written: `` `/api/v1/${resource}/${id}` `` reads as `/api/v1/{}/{}`, so
`**/things/{}` does not match it and the call passes.

By default the same path filter applies to declared nullable returns. With
`getterPathPatternsOnlyForInferred` enabled, a declared `Promise<Widget | null>`
requires the wrapper even on `/summary` or a dynamic URL. A `Promise<Widget[]>`
on `/summary` still passes when the pattern selects only `/items/*`.

## Disallowed

```ts
// backend/users.ts
import { cache } from "react";

type MaybeUser = { id: string } | null;

export async function getUserRoute(id: string): Promise<MaybeUser> {
  return getUserById(id);
}

export const loadUser = cache(
  async (id: string): Promise<MaybeUser> => getUserById(id),
);
```

## Allowed

```ts
// backend/users.ts
import { cache } from "react";

type MaybeUser = { id: string } | null;

export async function getUserRoute(id: string): Promise<MaybeUser> {
  return nullableEntity(getUserById(id));
}

export const loadUser = cache(
  async (id: string): Promise<MaybeUser> => nullableEntity(getUserById(id)),
);
```

## Limits

Exported functions passed to `cache` from `"react"` (including aliased, namespace, default, CommonJS, and `const`-aliased imports, plus transparent TypeScript wrappers and `.call`/`.apply`) are checked using the inner function's nullable return type (or the variable declarator's type annotation). `cache` imported from another module or resolved dynamically stays unreported. A callee whose own name is `call` or `apply`, such as `rpc.call("/users/1")` or `rpc.call(...args)`, is matched as that callee before forwarding is considered. `requiredWrapperCallee` matches the local binding, so `import { nullableEntity as wrap }` with `requiredWrapperCallee: "wrap"` still accepts `wrap(getUser())`. The imported name `nullableEntity` matches as well. A getter pattern does the same: `import { lookup as getUser }` matches both `^getUser$` and `^lookup$`.

Another file's re-export is not visible here. `import { get } from "./barrel.mjs"` stays unreported when `barrel.mjs` is `export { serverApi as get } from "./server-api"` or `export * from "./server-api"`. A parameter default such as `function run({ get } = serverApi)` is not judged, because the caller can pass a different object. `.apply` with a non-literal argument list is not rewritten. `nullableEntity.call(serverApi.get("/users/1"))` and `nullableEntity.apply(serverApi.get("/users/1"), [])` use the getter only as `this`, so the fetch is still unwrapped, including when that wrapper binding is unresolved. An unresolved receiver that is not the wrapper, such as `rpc.call(getWidget())`, stays unanalyzable. A forwarded argument of an unresolved wrapper stays `unanalyzable`. `nullableEntity.call(null, serverApi.get("/users/1"))` passes the getter through.

## Related rules

- [`no-global-fetch-outside-helper`](no-global-fetch-outside-helper.md)
  centralizes another server I/O boundary.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/server-require-nullable-fetch-wrapper.md)
