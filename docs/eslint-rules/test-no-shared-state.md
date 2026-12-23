# `no-mistakes/test-no-shared-state`

## Why

Mutable module-scope state leaks between tests and turns order or parallelism
into hidden input.

## Disallowed

```ts
let currentUser;
test("first", () => {
  currentUser = makeUser();
});
test("second", () => expect(currentUser).toBeDefined());
```

## Allowed

```ts
test("user", () => {
  const currentUser = makeUser();
  expect(currentUser).toBeDefined();
});
```

```ts
let cart;
beforeEach(() => {
  cart = new Cart();
});
test("adds an item", () => {
  cart.add({ id: 1 });
  expect(cart.size).toBe(1);
});
```

## Limits

An assignment in `beforeEach` or `afterEach` is a reset when every call of the
hook runs it and the new value does not read the variable. It covers later
assignments, updates, property writes, and mutating calls on that variable in
the tests the hook applies to. An assignment behind a condition, loop, `catch`,
or earlier `return` is not that reset, and neither is `??=`,
`list = list.concat(item)`, or a value that reads the variable through a local,
as in `const next = id + 1; id = next`. Assigning a property in the hook, such as
`state.items = []`, is not a reset of `state`.

A reset covers only new objects. An object the hook takes from elsewhere is
still shared:

- After `state = { ...defaults }`, `state.count = 1` is allowed and
  `state.items.push(1)` is reported.
- A lookup, such as `users.find(...)`, `users.at(0)`, `cache.get(id)` or
  `store.getState()`, an element of a copied list, such as `[...users][0]`, and
  a function of this file that returns a shared object give a shared object.
- `users = []; users.push(admin)` and `Object.assign(state, defaults)` put a
  shared object into a new one, in the hook, the test or a function of this file.
- The result of any other call or constructor counts as new, so an imported
  factory that returns a cached object is not detected. What the call was given
  stays shared: after `store = createStore(defaults)`, `store.name = "a"` is
  allowed and `store.items.push(1)` is reported.
- With `afterEach` alone, the first test gets the value from the declaration, so
  that value has to be new too.

A reset does not cover concurrent tests, which share the value of the last hook
call: `it.concurrent`, `describe.concurrent`, or the `concurrent` option, unless
an inner call turns it off. Options that this file cannot read count as
concurrent, and only a literal `sequential: true` counts as sequential. Concurrency set in the Vitest configuration is not
visible here.

A new array, such as `list = []`, is an older and looser case: it counts as
cleanup behind a condition and for concurrent tests too.

A `mock*` binding read by a Vitest `vi.mock` factory stays quiet when a test assigns it. That includes `(vi as typeof vi).mock`, `vi["mock" as const]`, `const { vi: runner } = require("vitest"); runner.mock`, and `vi.mock("./dependency", (() => ({ mockItems })) as any)`. A namespace `v.test`, a Playwright default import, `test["only"]`, optional chaining, and one top-level `const` alias are the same test callback. A top-level `const suite = v.describe` is still that suite, so a hook inside it does not cover tests outside it. A comma callee such as `(0, v.describe)` is that same suite. `const suite = v.describe.serial` keeps the serial modifier. A nested binding that reuses a namespace import's local name is not that namespace, including a cast such as `(v as any).test`. Namespace setup hooks such as `v.beforeEach` are the same cleanup boundary as a named import. Vitest's default import is not a runner. `import { default as vt } from "vitest"` is that same namespace, so a write inside `vt.test` is checked. A computed identifier key is not a static modifier. A computed identifier method, such as `entries[set]("x")`, is not a mutating call. A default import does not capture a factory reference: `import vt from "vitest"; const alias = vt; alias.mock("./dep", () => ({ mockItems }))` still reports a later `mockItems.push(1)`, including a nested `const vt = alias`. `const runner = require(specifier); const check = runner.test` and `const { test: check } = runner` report `unanalyzable` when `specifier` is not static. `let runner = require(specifier)` stays silent. A top-level `const check = v.test` is recorded, so a nested parameter named `check` is not that test. `v.describe.configure({ mode: "serial" })` marks the file serial. A nested function that another call invokes, such as `(consume as any)(update())`, is still checked. A shadowed call such as `(update as () => void)()` does not make an outer `function update` count as called. A cast around the function itself, such as `const update = (() => shared.push(1)) as () => void` followed by `update()`, or `((() => shared.push(2)) as () => void)()`, is still a called function.

Static string and expression-free template `call` / `apply` members register
that same test, suite, or hook. A literal `.apply` list may contain an inline or
named callback. For example, `test["call"](null, "case", callback)` and
`test.apply(null, ["case", callback])` share the ordinary test boundary.
`describe.apply(null, ["suite", callback])` owns only the hooks and tests inside
that callback; its cleanup does not cover sibling tests. Forwarded `beforeEach`
and `afterEach` callbacks keep their ordinary cleanup boundaries.
Nested intrinsic forwarding, such as
`test.apply.apply(test, [null, ["case", callback]])`, retains the final callback
boundary when each forwarded argument list is a literal array. Arbitrary nested
arrays do not register their contained functions.

An opaque `.apply` list, a sparse list, a list containing a spread, or a `.call`
argument spread is not followed. A function supplied only as the forwarding
receiver is not a registered callback. Parameter-default destructuring patterns are not
inferred: `function run({ test } = runner)` can receive another object.

A runner re-exported by another file is not visible here.

```ts
import { check } from "./barrel";
check("hidden", () => {
  counter += 1;
});
```

`barrel` may be `export { test as check } from "vitest"` or `export * from "vitest"`.

## Related rules

- [`no-vitest-sequential`](no-vitest-sequential.md) prevents serial ordering
  from masking shared state.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/test-no-shared-state.md)
