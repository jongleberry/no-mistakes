# `no-mistakes/test-no-error-message-matching`

## Why

Error text changes frequently and is often user-facing copy. Tests should prove
the stable error type, code, or structured behavior instead.

The rule follows imports from `bun:test`, including
`runner.expect(error.message).toBe("failed")` when `runner` is the module namespace.

## Disallowed

```ts
expect(error.message).toContain("user not found");
```

## Allowed

```ts
expect(error).toBeInstanceOf(NotFoundError);
expect(error.code).toBe("USER_NOT_FOUND");
```

## Limits

Playwright namespace and default-runner `.expect` members retain assertion
identity, including immutable namespace aliases. Vitest, Jest, and Playwright
runner imports and immutable same-file aliases establish the test body for
message equality and `.includes` checks. A Vitest default import used as a
namespace, such as `import vt from "vitest"; vt.test(...)`, establishes that
body. Calling that default import directly does not. `import vt from "vitest"; vt.expect(err.message)` is an expect binding. `import { test } from "vitest"; test.expect(err.message)` is not. Nested parameters and mutable aliases
do not establish runner identity. Assert the error type or code instead of its
message, regardless of runner or assertion spelling.

A renamed `expect`, a namespace member, a string or expression-free template key, optional chaining, a comma callee, and one `const` alias are the same assertion. `err.body.message` stays allowed. A computed identifier key is not a static name. A module-scope call named `expect` is checked whatever its source is, including `@playwright/test`, `./setup`, `bun:test`, `chai`, `const { expect } = require("vitest")`, and a local `const`, `let`, or `function` named `expect`. A parameter or other nested-scope binding named `expect` is not. A string key `["call"]` forwards like `.call`, including `expect(err.message).toMatch["call"](null, "x")`. A second `.call`, such as `vt.expect.call.call(other, err.message)`, is not that expect, while `vt.expect.call(null, err.message)` is. The same nested `.call` on an expect from a non-static `require` stays silent and does not report `unanalyzable`. A CommonJS program wrapper is still module scope.

`expect` brought in through another file is not visible here.

Captured-value analysis follows preceding immutable identifier declarations in
the same file. Mutable bindings, writes, forward reads, cycles, dynamic computed
keys, parameters, destructured bindings, helper returns, and object-container
reads do not prove that identity. Reads crossing a dynamic `with` scope or a
non-strict scope containing a potential direct `eval` call are not followed:
the latter can introduce a nearer binding that static scope resolution misses.
The added value analysis keeps the existing assertion and test-body boundaries;
it does not turn arbitrary string operations outside tests into findings.
Captured `err.body.message` values keep the existing body-message exemption.
For captured values, `as string`, `<string>`, non-null, optional-chain, and
comma-last wrappers preserve provenance. Erased `satisfies` wrappers preserve
both the captured value and the expectation identity, including
`const text = error.message satisfies string`. Keep that type check when
rewriting the capture to `error.code`. Other asserted types are outside the
captured-value proof.
References that cross a function-declaration scope are also skipped because a
hoisted function can run before the capture is initialized. Expression callbacks
created after their captured values can still be checked.

```ts
import { text } from "./captured-error";
expect(text).toBe("missing"); // The value's origin is in another file.

const selected = error[key]; // `key` is not a static property name.
expect(selected).toBe("missing");

function check({ message: value } = error) {
  expect(value).toBe("missing"); // A parameter default does not prove each argument.
}
```

In a non-strict CommonJS/script function, direct eval can insert a nearer
variable even when the call is inside a nested block. The captured-value proof
does not follow that dynamic environment:

```js
// fixture.cjs: no "use strict"
const captured = error.message;
const checkScript = () => {
  {
    eval("var captured = 'ordinary'");
  }
  expect(captured).toBe("ordinary"); // This reads the eval-created local value.
};
checkScript();
```

An immutable local alias of a proven module-level expectation remains the same
assertion: `const local = check; local(error.message).toEqual("missing")` inside
a function is reported when `check` imports Vitest's `expect`. A local alias of
a parameter or an unrelated function is not that binding. A nested binding
named `expect` is followed only when its constant initializer proves that
identity; its spelling alone is insufficient.

```ts
import { check } from "./barrel";
check(error.message).toMatch("missing");
```

`barrel` may be `export { expect as check } from "vitest"` or `export * from "vitest"`.

Calls rooted at `test` or `it` retain the existing conservative test-body
reporting, including parameters and nested local bindings with those names.
Those names alone do not prove framework identity, but they do not exempt a
message comparison that the rule already checked. For example,
`function run(test) { test("case", () => error.message === "expected"); }`
still reports. Use an error type or code comparison instead. Binding-aware
runner aliases add supported forms; a renamed parameter such as `check`
without a proven runner initializer stays unknown.

## Related rules

- [`test-no-shared-state`](test-no-shared-state.md) keeps tests isolated.

The rule recognizes `import { default as vt } from "vitest"` when `vt.test` registers the test or `vt.expect` makes the assertion.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/test-no-error-message-matching.md)
