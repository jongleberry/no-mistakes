# `no-mistakes/no-banned-import-outside-allowed-paths`

## Why

Some APIs must be centralized in helpers so permissions, caching, and error
handling stay consistent. Re-exporting a banned binding keeps it reachable.
Calling a method on a banned named export uses that capability, even when the import is renamed.

## Disallowed

```ts
// web/app/page.ts
import { fetchUser } from "@app/data";
fetchUser("123");
export { fetchUser } from "@app/data";
```

## Allowed

```ts
// web/lib/api/user.ts
import { fetchUser } from "@app/data";
export { fetchUser };
```

## Limits

Same-file imported capability calls also include comma callees, optional calls,
and static `.call` / literal-array `.apply` forwarding, including string,
expression-free template, and other static computed member keys. `import name = require("pkg")`,
`(require as NodeRequire)("pkg")`, and `require("pkg" as const)` are the same module.
A cast around an immediately invoked function does not hide an assignment of a banned export.
An explicitly banned export named `call`
or `apply` takes precedence at every forwarding step, including
`namespace.call.call(null)`. Unmatched nested intrinsic forwarding follows its
explicit receiver: `clear.call.call(other, null)` invokes `other()` and is not
attributed to `clear`. Dynamic member keys, spread
`.call` arguments, and opaque, sparse, or spread `.apply` argument arrays are
not resolved through forwarding. Calls still use the existing scope and
assignment tracking, so a shadowed binding does not inherit the import identity.

Another file's re-export is not visible here. `import { load } from "./barrel.mjs"; load(id)` stays unreported when `barrel.mjs` is `export { fetchUser as load } from "@app/data"` or `export * from "@app/data"`. A parameter default such as `function run({ fetchUser } = api)` is not judged, because the caller can pass a different object.

## Related rules

- [`no-global-fetch-outside-helper`](no-global-fetch-outside-helper.md) applies
  the same boundary pattern to global `fetch`.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-banned-import-outside-allowed-paths.md)
