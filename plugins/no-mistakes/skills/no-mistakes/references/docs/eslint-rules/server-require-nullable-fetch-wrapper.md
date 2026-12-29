# `no-mistakes/server-require-nullable-fetch-wrapper`

## Why

Nullable entity getters need one configured wrapper so a missing entity maps to
the same `null` or response behavior in every server handler.

## Fetched path

A file name cannot tell a list getter from a single-entity getter, because one
file often holds both. `getterPathPatterns` judges the path each call fetches:
with `**/things/{}`, `serverApi.get(`/api/v1/things/${id}`)` is reported and
`serverApi.get("/api/v1/things")` is not. A path the file does not spell is
reported as unanalyzable instead of passing.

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

## Options

The schema accepts an options object.

```js
{
  rules: {
    "no-mistakes/server-require-nullable-fetch-wrapper": ["error", {
      getterCalleePatterns: ["^getUserById$"],
      requiredWrapperCallee: "nullableEntity",
      nullableReturnTypeNames: ["MaybeUser"],
      includePathPatterns: ["backend/**"]
    }]
  }
}
```

- `getterCalleePatterns` and `requiredWrapperCallee` are required.
- `includePathPatterns` and `excludePathPatterns` scope matching files.
- `nullableReturnTypeNames` adds nullable return-type hints.
- `inferNullableFromTopLevelEntityPath` and `topLevelEntityPathPatterns`
  enable path-based nullable inference.
- `getterPathPatterns` narrows which getter calls need the wrapper, by their
  first argument. See [Getter paths](#getter-paths).
- `getterPathPatternsOnlyForInferred` defaults to `false`. Set it to `true` to
  filter only fetches inferred from `topLevelEntityPathPatterns`. Declared
  nullable returns then require the wrapper even for unknown or unmatched paths.

Optional lists default to empty and inference defaults to `false`.

`unanalyzable` is `"finding"` or `"ignore"`. It defaults to `"finding"`. A
getter or wrapper whose import cannot be resolved reports `unanalyzable`
instead of a definite `wrapper` finding or a silent pass. `"ignore"` drops
only that uncertain report, including a known getter nested in an unresolved call. A known member that matches no getter pattern stays
quiet. An unresolved call between a getter and its wrapper does not hide that
wrapper.

An import rename is spelled back to the imported name before the getter pattern is tested. `require("./api")`, `import Api = require("./api")`, and `import * as api` spell the member the same way. `require("./api").getWidget("1")` is that getter, and so is `const read = require("./api").getWidget`. `import * as api from "./data"; const read = api.getWidget` is that getter too. `require("./data").api.getWidget("1")` matches `api.getWidget`, and so does `const getWidget = require("./data").api.getWidget` and `const group = require("./data").api; const read = group.getWidget`. `const svc = require("./data").services.api; svc.getWidget("1")` keeps `services.api.getWidget`. `require(moduleName).api.getWidget("1")` is unanalyzable. A getter pattern the rule cannot parse, such as `api.(getWidget|getGadget)`, stays unanalyzable instead of proving the member is not a getter. `var api = require("./data")` followed by `const { getWidget: read } = api` is that getter too, and a later write to `api` is unanalyzable. `const { api: { getWidget: read } } = require("./data")` is `api.getWidget`, and a nested pattern with no default stays that member. `const { api: { getWidget: read } = fallback } = require("./data")` reports `unanalyzable` when `fallback` is not that `api` member, including a default whose qualified path differs. A default on the bound name, such as `getWidget: read = missing`, reports `unanalyzable` when that default is not the same import. A type alias or type parameter named `require` does not hide the loader. `let read; read = require("./data").getWidget` is that getter. A read inside a function, when that import is assigned outside that function and later in the file, reports `unanalyzable`. A deferred read also reports `unanalyzable` if a later write can replace a matched import with a local value. A call through an object rest binding from a require reports `unanalyzable` when its member can match the configured getter. A non-static class field is that same deferred read. A static field keeps source order. `let { read }` or `let [read]` later assigned that getter is the same getter, and a destructure that is never assigned an import stays quiet. A destructure of a local value does not make a later write of that value unanalyzable. `let read = target` before `target` is assigned an import is not that import, and a later `read = target` reports `unanalyzable`. `({ getWidget: read } = require("./data"))` is that getter, and a destructuring assignment whose member cannot be resolved reports `unanalyzable`. A default on that assignment stays the getter only when it is the same import, and any other default is `unanalyzable`. An assignment that is not an import stays quiet, and a second write is unanalyzable. `require(moduleName)()` and `require?.(moduleName)("1")` are unanalyzable. A dynamic module or member stays unanalyzable, including `const { getWidget } = require(moduleName)` and `api.getWidget.call` when `api` itself cannot be resolved. `const { api: client } = require(moduleName); client.getWidget("1")` is unanalyzable when a getter pattern ends in `getWidget`, and `client.other("1")` stays quiet. `api[method]("1")` after `import * as api` reports unanalyzable because the member has no static name. `import type * as api` does not. `const api = data.default` followed by `api.getWidget("1")` spells `default.getWidget`, and so does `data.default.getWidget("1")`. `const { getWidget: read } = api` spells `default.getWidget`, and the same destructure of the namespace itself stays `getWidget`. `const { default: { getWidget: read } } = data` keeps that `default` prefix, and consuming `default` again spells `default.default`. An ordinary default import keeps the member name without that prefix. `api["getWidget"]("1")` stays that getter. `load().getWidget("1")` and `items[method]("1")` stay quiet when `load` and `items` are not imports. `wrapNullable(getWidget())` is not inside the wrapper when `wrapNullable` is `require(moduleName)` or `const { wrapNullable } = require(moduleName)`, so that getter reports unanalyzable. `require("./wrap").wrapNullable(getWidget())` is still inside. `"ignore"` drops that report instead of falling through to a definite wrapper finding. A local function named `require` is not the loader. An optional call, a comma callee, `satisfies` or `as` around the exported function or the receiver, and `.call` or a literal-array `.apply` inside the wrapper are the same call. `import * as data from "./data"; data.api.getWidget("1")` spells `api.getWidget`. `import { api } from "./data"; const { getWidget: read } = api` is that getter too.

## Getter paths

Each entry is a glob (`*` stays within one path segment, `**` crosses them) or a
`/regex/`; one that does not compile fails the rule when it loads. So does a glob
that can match no path as read below: a `{` or `}` that cannot be part of `{}`, a
`#`, a trailing `/` on anything longer than `/`, or only placeholders and
slashes, such as `{}/{}`. `?` is a wildcard for one character, not a query. A
pattern with a `/` at both ends is a `/regex/`, so `/api/v1/things/` is a regular
expression, and a `/regex/` is not checked this way.

The callee must match `getterCalleePatterns`. By default, `getterPathPatterns`
filters every checked getter. With `getterPathPatternsOnlyForInferred: true`,
only fetches inferred from `topLevelEntityPathPatterns` need a matching URL.
Declared nullable returns require the wrapper even when the URL is unknown
or matches no pattern. Omitting `getterPathPatterns` or setting it to `[]`
disables URL filtering. For `.call` and `.apply`, the path is the forwarded
first argument.

The path is read from the argument like this:

| Argument | Path |
| --- | --- |
| `"/api/v1/things"` | `/api/v1/things` |
| `` `/api/v1/things/${id}` `` | `/api/v1/things/{}` |
| `"/api/v1/things/" + id` | `/api/v1/things/{}` |
| `` `${base}/things` `` | `{}/things`, even when `base` is a `const` |
| `PATH`, where `const PATH = "/api/v1/things"` | the path `PATH` spells |
| `` `/api/v1/things?page=${page}` `` or `"/things#top"` | cut at `?` or `#` |
| `"/api/v1/things/"` | `/api/v1/things`, a trailing `/` is dropped |
| `` `/api/v1/things${query}` `` | `/api/v1/things{}` |
| `"/api/v1/things/{}"` (literal braces) | `/api/v1/things/%7B%7D` |
| `path` (parameter, `let`, import), `paths.things`, `build(id)`, `` `${path}` ``, a conditional | unknown |
| `` `${BASE}/${id}` ``, `thingsPath() + "/" + id`, `` `/${id}` `` | unknown: only placeholders and slashes |
| `"/"` | `/` |

`{}` is the placeholder, one for each template expression and each unknown `+`
operand. Literal braces are percent-encoded, so `{}` in a pattern only ever means
an expression; `*` matches a placeholder or literal text. When the filter applies, an
unknown path reports `unanalyzablePath`, which `unanalyzable: "ignore"` drops.
To fix it, write the path where the getter is called.

A partly spelled path is judged as written. `` `/api/v1/${RESOURCE}/${id}` `` reads
as `/api/v1/{}/{}`, even when `RESOURCE` is a `const` in the file, so
`**/things/{}` does not match it and the call passes.

```js
{
  'no-mistakes/server-require-nullable-fetch-wrapper': ['error', {
    getterCalleePatterns: ['^serverApi\\.get$'],
    requiredWrapperCallee: 'nullableEntity',
    inferNullableFromTopLevelEntityPath: true,
    topLevelEntityPathPatterns: ['lib/**'],
    getterPathPatterns: ['/api/v1/*/{}']
  }]
}
```

## Fix

Wrap the configured getter within the same function boundary using the required
wrapper, or narrow the configured getter/path policy.

## Limits

Exported functions passed to `cache` from `"react"` (including aliased, namespace, default, CommonJS, and `const`-aliased imports, plus transparent TypeScript wrappers and `.call`/`.apply`) are checked using the inner function's nullable return type (or the variable declarator's type annotation). `cache` imported from another module or resolved dynamically stays unreported. A callee whose own name is `call` or `apply`, such as `rpc.call("/users/1")` or `rpc.call(...args)`, is matched as that callee before forwarding is considered. `requiredWrapperCallee` matches the local binding, so `import { nullableEntity as wrap }` with `requiredWrapperCallee: "wrap"` still accepts `wrap(getUser())`. The imported name `nullableEntity` matches as well. A getter pattern does the same: `import { lookup as getUser }` matches both `^getUser$` and `^lookup$`.

Another file's re-export is not visible here. `import { get } from "./barrel.mjs"` stays unreported when `barrel.mjs` is `export { serverApi as get } from "./server-api"` or `export * from "./server-api"`. A parameter default such as `function run({ get } = serverApi)` is not judged, because the caller can pass a different object. `.apply` with a non-literal argument list is not rewritten. `nullableEntity.call(serverApi.get("/users/1"))` and `nullableEntity.apply(serverApi.get("/users/1"), [])` use the getter only as `this`, so the fetch is still unwrapped, including when that wrapper binding is unresolved. An unresolved receiver that is not the wrapper, such as `rpc.call(getWidget())`, stays unanalyzable. A forwarded argument of an unresolved wrapper stays `unanalyzable`. `nullableEntity.call(null, serverApi.get("/users/1"))` passes the getter through.

## Suppression

```ts
// backend/users.ts
export async function getUserRoute(id: string): Promise<User | null> {
  // eslint-disable-next-line no-mistakes/server-require-nullable-fetch-wrapper -- caller maps a null result to 404
  return getUserById(id);
}
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.

## Related rules

- [`no-global-fetch-outside-helper`](no-global-fetch-outside-helper.md)
  centralizes another server I/O boundary.
