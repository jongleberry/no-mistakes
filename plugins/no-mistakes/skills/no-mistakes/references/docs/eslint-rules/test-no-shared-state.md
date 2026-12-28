# `no-mistakes/test-no-shared-state`

## Why

Mutable module-scope state leaks between tests and turns order or parallelism
into hidden input.

The rule recognizes renamed and namespace imports of `test`, `it` and `describe` from
`bun:test`. Bun conditions can follow a modifier, as in
`test.concurrent.if(true)` and `suite.test.only.todoIf(false)`.
The hoisted factory check covers Bun’s `vi.mock`. Native `mock.module` runs
in place.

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

## Options

- `allowBeforeAllAssignments` defaults to `false`. Set it to `true` to count
  recognized `beforeAll` resets as cleanup for the owning suite when it runs
  in parallel. Serial scopes already count these resets.
- `unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. A
  `.test`, `.it`, or `.describe` call whose receiver comes from a non-static
  `require` reports `unanalyzable`. `.skip` and `.each` on that call, such as
  `vt.test.skip(...)` and `vt.test.each(rows)(...)`, report `unanalyzable` too. A destructured `test`, `it`, or `describe`
  from that require, such as `const { test: check } = require(specifier)` or
  `const { test } = require(specifier)`, reports
  `unanalyzable`, including `check.skip(...)`. A `const` alias of that binding, such as
  `const run = check` and `const again = mid` after `const mid = check`, reports
  `unanalyzable` too. A `let` alias does not. `const check = require(specifier).test`
  followed by `check.skip(...)` does too, and so does `const run = check`. A computed modifier such as
  `check[modifier](...)` stays silent. A computed runner selection such as
  `vt["test"](...)` stays silent, while `vt.test(...)` and `test["only"](...)` still register. `const { ["runner"]: runner } = require(moduleName); runner.test(...)` stays silent, while `const { runner } = require(moduleName)` does not. A later write of that destructure, such as
  `let { test: check } = require(specifier); check = localHelper`, does not.
  A destructured `expect` does not. A string-literal key such as
  `const { ["test"]: check } = require("vitest")` retains the runner binding.
  A call through `const check = require(spec)["test"]` reports
  `unanalyzable`, just like `const check = require(spec).test`. A call through
  `const check = require(spec)[key]` stays silent when the key is a runtime
  value. `let vt = require(spec); vt.test(...)` and a stable
  `let { runner } = require(specifier); runner.test(...)` also report
  `unanalyzable`. A later write of `runner`, and `let { [key]: named }`, do not.

`const vt = require("vitest")`, `const { test } = require("vitest")`,
`const check = require("vitest").test`, `const check = require("vitest")["test"]`,
`import vt = require("vitest")`, and `const { test } = require("@playwright/test")`
register tests. A later write, such as `let { test: check } = require("vitest"); check = local`,
does not enter test scope. Vitest's default import is not a test callee. A type assertion
on an array, such as `[] as string[]`, is still a mutable initializer, and
`list = [] as string[]` inside `beforeEach` is still a reset. `new (Map as typeof Map)()` is still a mutable Map. A type-only default import, such as `import type vt from "vitest"`, is not a namespace. A push through a
type assertion, a non-null assertion, or a cast method, such as
`(bag as any[]).push(1)`, `bag!.push(1)`, and `(bag.push as any)(1)`, is still
that shared mutation. A named callback wrapped in `as` or `!`, such as
`test("case", run as typeof run)` or `test("case", run!)`, is still that callback.
A trailing non-callback, such as `test("case", run, timeout)` or `test("case", run, timeout as number)`, does not replace it.
A suppression on `vt.test` silences the unresolved-registration advisory.
A nested pattern such as `const { pkg: { vt } } = require("vitest")` is not traced
to the inner binding.

## Fix

Create mutable values inside each test or reset them in the lifecycle hook that
owns the test isolation boundary.

For a forwarded registration, keep the registration and move the mutable value
into its callback. For example, rewrite
`test.apply.apply(test, [null, ["case", () => { shared.push(1); }]])` to
`test.apply.apply(test, [null, ["case", () => { const local = []; local.push(1); }]])`.
The same callback-local rewrite applies to direct calls, `.call`, and literal
`.apply` lists; suite and hook forwarding does not extend cleanup to sibling tests.

## Limits

An assignment in `beforeEach` or `afterEach` is a reset when the hook runs for
every test in the file that uses the variable: it stands at the top of the file,
or directly in a suite that holds every use, or each suite that uses the variable
has such a hook. A suite or test that is passed by name counts where it is
registered, so every call that registers it must stand in such a suite. A hook in
another suite, in an unknown wrapper such as `describeDb(...)`, in a helper
function, or behind a condition is not a reset. Neither is an assignment behind a condition, loop,
`catch`, or earlier `return`, nor `??=`, `list = list.concat(item)`, or a value
that reads the variable through a local, as in `const next = id + 1; id = next`.
`beforeAll` is not such a reset, and an assignment in a `describe` body is always
reported.

A reset allows a test to assign the variable itself. Writes below the variable,
such as `user.name = "a"` or `users.push(user)`, are allowed only when every value
that the variable can hold at that point is new and visible in this file:

- a literal, array or object of new values, `new Map()`, `structuredClone(...)`,
  `cloneDeep(...)`, or a function of this file that does nothing but return one;
- a call of an imported function or class whose arguments are all new, such as
  `makeUser()` or `new Cart([])`.

`const makeUser = require("./make-user")` is an imported function too. A method of
an imported or `require`d object is not, because the object can be a store or an
array. Only `import * as factories` makes `factories.makeUser()` an imported
function.

This includes what the test itself assigns before the change, and the first value
in the declaration when only `afterEach` resets. Every other value keeps the report:
`{ ...defaults }`, `users.find(...)`, `store.getState()`,
`vi.importActual("./config")`, `makeUser(defaults)`, a local or parameter of the
hook. So does any other use of the object outside the tests, such as
`users.push(admin)`, `cart.open()` or `state.items = []` in the hook. In a test,
adding a shared object, `users.push(admin)`, or handing the object to other code
than `expect` keeps the report for deeper writes, such as `users[0].name = "a"`.

Two shared values are not detected: an imported function that returns a cached
object, and `id = nextId()` where `nextId` reads `id`.

A reset does not cover concurrent tests, which share the value of the last hook
call: `it.concurrent`, `describe.concurrent`, or the `concurrent` option, unless
an inner call turns it off. A suite passed by name, as in `describe("s", suite)`,
is read like an inline one, with its own hooks and the mode of that call. When
several calls register the same function, each one needs a reset. The same holds
for a plain call of it. Any other use, such as `run.call(null)`, a cast call or a
list of functions, can run it at an unknown time, so the finding stays.
Options that this file cannot read count as concurrent, and only a literal
`sequential: true` counts as sequential. Concurrency set in the Vitest
configuration, and the `concurrency` option of `node:test`, are not visible here.

A new array, `Map` or `Set`, such as `list = []`, is an older and looser case: it
counts as cleanup behind a condition and for concurrent tests too. That cleanup
covers `list.push(1)` in a concurrent test, and when the hook assignment is
behind a condition, even if the test assigns a value that is not new.

When the test is not concurrent and the hook certainly runs for every use of
the variable, a mutating call is reported when the test assigns a value that is
not new and that assignment can run before the call. A write later in the same
loop body can run on the next pass, and a write in a callback such as
`groups.forEach((group) => { list = group })` can run first. The same holds for a
mutating call in a helper, such as `const add = () => list.push(1)`, and in a
`catch` when the write is in its `try`. A write that can only run after the call,
such as `list.push(1); list = shared` or `cart.add(1); cart = shared`, does not
count, nor does one on the other branch of an `if`. When the order is not certain,
as in a class field or the test of a `case`, the call is reported.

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

## Suppression

```ts
let sharedConnection;
test("connects", () => {
  // eslint-disable-next-line no-mistakes/test-no-shared-state -- suite intentionally tests module singleton initialization
  sharedConnection = createConnection();
});
test("reuses the connection", () => expect(sharedConnection).toBeDefined());
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names
`test-no-shared-state` or `no-mistakes/test-no-shared-state`.
Directive-looking string literals do not.

## Related rules

- [`no-vitest-sequential`](no-vitest-sequential.md) prevents serial ordering
  from masking shared state.
