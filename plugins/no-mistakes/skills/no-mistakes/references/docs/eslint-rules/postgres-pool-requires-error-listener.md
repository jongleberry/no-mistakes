# `no-mistakes/postgres-pool-requires-error-listener`

## Options

```js
{
  "no-mistakes/postgres-pool-requires-error-listener": [
    "error",
    { extraModules: ["@example/database"] },
  ],
}
```

`extraModules` is an optional array of exact module names exporting a compatible
`Pool`. It defaults to `[]` and adds to the built-in `pg` module; it does not
replace it. The same destructuring support applies to configured compatible
modules. Subpaths and cross-file re-exports are not inferred. This rule is
opt-in and is not enabled by `configs.recommended` or `configs.strict`.

`require("pg")`, `import pg = require("pg")`, and a `const` destructure of that
module object are the same `Pool` as a named import. A computed key that is a
string after a TypeScript assertion, such as `pg["Pool" as const]` or
`pool["on" as const]("error", handler)`, is that static name. A `let` binding,
a reassignment, a shadowed `require`, and a static import of another module are
not a pool. A resolved specifier is matched by that string, including a module
named `unresolved`.

`unanalyzable` is `advise` (the default), `report`, or `ignore`. A dynamic
specifier such as `require(flag)` used as `new pg.Pool()` is reported with
`unanalyzable` unless the policy is `ignore`. `advise` and `report` use the
same message. `ignore` omits only that finding.

## Fix

Bind the pool locally and attach its idle-client error listener where it is
created. Log or handle the failure according to the application's policy. The
rule has no autofix because it cannot choose that policy for the application.
Passing the pool to a helper such as `attach(pool)` still produces a finding,
even if the helper registers the listener. Move the registration beside
construction or document the helper's ownership with a suppression.

## Suppression

```ts
import { Pool } from "pg";

// eslint-disable-next-line no-mistakes/postgres-pool-requires-error-listener -- external owner registers this pool
export const pool = new Pool({ host: "example.invalid" });
```

The shared suppression helper also supports these comments:

```ts
import { Pool } from "pg";

// no-mistakes-disable-next-line postgres-pool-requires-error-listener
export const pool = new Pool({ host: "example.invalid" });
```

```ts
import { Pool } from "pg";

export const pool = new Pool({ host: "example.invalid" }); // no-mistakes-disable-line postgres-pool-requires-error-listener
```

```ts
// no-mistakes-disable-file postgres-pool-requires-error-listener
import { Pool } from "pg";

export const pool = new Pool({ host: "example.invalid" });
```
