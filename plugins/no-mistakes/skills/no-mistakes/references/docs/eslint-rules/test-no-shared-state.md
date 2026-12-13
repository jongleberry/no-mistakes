# `no-mistakes/test-no-shared-state`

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

## Suppression

```ts
// eslint-disable-next-line no-mistakes/test-no-shared-state -- suite intentionally tests module singleton initialization
sharedConnection = createConnection();
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names
`test-no-shared-state` or `no-mistakes/test-no-shared-state`.
Directive-looking string literals do not.
