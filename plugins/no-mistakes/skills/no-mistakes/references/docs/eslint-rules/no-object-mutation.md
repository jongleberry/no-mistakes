# `no-mistakes/no-object-mutation`

> Deprecated with no replacement. Existing explicit configurations remain supported
> and keep producing the same lint findings.

Opt-in. Enabling this rule does not change the analyzer. A file that skips the
rule can still mutate, and a write the analyzer cannot follow stays Unknown.

## Options

| Option       | Default | Effect                                                                                                                                                                                                                                                                                                                                                                                                                        |
| ------------ | ------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `module`     | `true`  | Member writes and mutating calls on objects bound at module scope.                                                                                                                                                                                                                                                                                                                                                            |
| `imported`   | `true`  | The same for imported bindings and their members.                                                                                                                                                                                                                                                                                                                                                                             |
| `parameters` | `true`  | The same for parameters and values reached from them.                                                                                                                                                                                                                                                                                                                                                                         |
| `calls`      | `true`  | `Object.assign`, `Object.defineProperty`, `Object.defineProperties`, and `Object.setPrototypeOf`, including those `Object` methods via `.call`, `.apply`, and `.bind`. `Reflect.set` and `Reflect.defineProperty`. `push`, `pop`, `shift`, `unshift`, `splice`, `sort`, `reverse`, `fill`, and `copyWithin`, including those array methods via `.call` and `.apply`.                                                          |
| `allowThis`  | `true`  | Allow `this` writes inside a class body, or in functions and methods declaring a TypeScript `this: T` parameter or attached JSDoc `@this {T}`. Arrows inherit that receiver; nested regular functions need their own declaration. With `false`, direct constructor `this.field = value` initialization of an own declared instance field remains allowed; nested callbacks, other writes, and mutator calls retain reporting. |
| `allow`      | `[]`    | Root names or dotted paths. `tables` allows `tables[key]`. `tables.users` allows `tables.users.id` but not a computed `tables[key]`.                                                                                                                                                                                                                                                                                          |

## Fix

Declare the value once. A spread copy is not a known object, so it does not
remove the blind spot.

```ts
export const tables = { users: "app.users", orders: "app.orders" } as const;

export function replicaClient(get) {
  return { client: { get } };
}

query(`SELECT id FROM ${tables.users} WHERE active`);

function listed(row) {
  return [row];
}

function indexed(xs) {
  return Object.fromEntries(xs.map((x) => [x, 1]));
}
```

`xs.reduce((acc, x) => { acc[x] = 1; return acc }, {})` is allowed because
its literal seed is locally owned. With an identifier seed such as `shared`,
`xs.reduce((acc, x) => { acc[x] = 1; return acc }, shared)` is still reported.
Build a fresh literal accumulator instead. `indexed` is another option that
builds the object in one expression.

`literal-rewrite.mts` declares `tables` once, so the query resolves
`app.users`, and `replicaClient` returns a known object. `rows-rewrite.mts`
is the rewrite for `rows.push(row)`: the return is a known array.
`literal-mutated.mts` assigns those fields afterward, invalidates the object,
and leaves the query unanalyzable. `rows-mutated.mts` records `rows.push(row)`
and still returns the import name, not a known array. Those files are under
`test-cases/codebase-analysis/no-object-mutation-literal/fixture/`.

There is no autofix. `Object.assign` onto an existing object is not the same
call as a fresh literal, including across files.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/no-object-mutation -- third-party cache
external.entries[key] = value;
```

```ts
// no-mistakes-disable-next-line no-object-mutation -- third-party cache
external.entries[key] = value;
```

`no-mistakes-disable-line` and `no-mistakes-disable-file` work the same way.
Do not use `guardrails` directives.
