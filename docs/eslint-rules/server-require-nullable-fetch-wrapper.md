# `no-mistakes/server-require-nullable-fetch-wrapper`

## Why

Nullable entity getters need one configured wrapper so a missing entity maps to
the same `null` or response behavior in every server handler.

## Disallowed

```ts
// backend/users.ts
type MaybeUser = { id: string } | null;

export async function getUserRoute(id: string): Promise<MaybeUser> {
  return getUserById(id);
}
```

## Allowed

```ts
// backend/users.ts
type MaybeUser = { id: string } | null;

export async function getUserRoute(id: string): Promise<MaybeUser> {
  return nullableEntity(getUserById(id));
}
```

## Limits

A callee whose own name is `call` or `apply`, such as `rpc.call("/users/1")` or `rpc.call(...args)`, is matched as that callee before forwarding is considered. `requiredWrapperCallee` matches the local binding, so `import { nullableEntity as wrap }` with `requiredWrapperCallee: "wrap"` still accepts `wrap(getUser())`. The imported name `nullableEntity` matches as well. A getter pattern does the same: `import { lookup as getUser }` matches both `^getUser$` and `^lookup$`.

Another file's re-export is not visible here. `import { get } from "./barrel.mjs"` stays unreported when `barrel.mjs` is `export { serverApi as get } from "./server-api"` or `export * from "./server-api"`. A parameter default such as `function run({ get } = serverApi)` is not judged, because the caller can pass a different object. `.apply` with a non-literal argument list is not rewritten. `nullableEntity.call(serverApi.get("/users/1"))` and `nullableEntity.apply(serverApi.get("/users/1"), [])` use the getter only as `this`, so the fetch is still unwrapped, including when that wrapper binding is unresolved. An unresolved receiver that is not the wrapper, such as `rpc.call(getWidget())`, stays unanalyzable. A forwarded argument of an unresolved wrapper stays `unanalyzable`. `nullableEntity.call(null, serverApi.get("/users/1"))` passes the getter through.

## Related rules

- [`no-global-fetch-outside-helper`](no-global-fetch-outside-helper.md)
  centralizes another server I/O boundary.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/server-require-nullable-fetch-wrapper.md)
