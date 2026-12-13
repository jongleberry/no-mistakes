# `no-mistakes/test-no-skips`

## Options

`allow` is a list of modifiers to permit. It defaults to `[]`; entries must be
one of `skip`, `skipIf`, `runIf`, `only`, `todo`, or `fixme`. An allowed
modifier produces no finding in supported import, global, or member-chain
forms; allowing `skip` or `fixme` also suppresses the matching Playwright
declaration-annotation finding.

```js
"no-mistakes/test-no-skips": ["error", { allow: ["todo"] }]
```

`testModules` names import specifiers whose exported `test` is Playwright's,
matching the specifier as written. It defaults to `[]`. List every specifier
form the tests use: `./fixtures` and `../fixtures` are different entries, and
the option applies to the whole config scope rather than one directory.
A default import stays silent even when its specifier is listed, because only
the exported `test` binding is admitted. `@playwright/test`'s default import
is Playwright `test` without `testModules`.

`unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. A
banned modifier whose receiver comes from a non-static `require` reports
`unanalyzable`.

A configured namespace and `const loaded = require("./custom-test")` both
export `test`, so `const { test } = loaded; test.skip` reports. `describe`
from that namespace is not that `test`. `ctx.skip`, `(ctx.skip as any)()`,
a cast `skip` binding, a callback cast to `any`, and `(v as typeof v).test.skip`
are skips. `const { test: check } = await require("vitest"); check.skip` is that same skip. `const { test: check } = await import("vitest" as string)` is too. `const check = require("vitest").test` and `require("vitest").test.skip` are too. A direct computed export off a `require` call such as `require("vitest")["test"].skip`, `const run = require("vitest")["test"]`, or `const runner = require(specifier); runner["test"].skip` stays silent. A static or immutable-const computed runner key on a namespace binding such as `import * as v from "vitest"; v["test"].skip` or `const vt = require("vitest"); vt["test"].skip` is still that skip. `const { ["test"]: check } = require("vitest"); check.skip` is still that skip. A computed destructure key that is not a string literal stays silent. A non-static specifier still reports `unanalyzable`. `const { test: check } = await import(moduleName)` reports `unanalyzable` when `moduleName` is not a static string. `const { test: check } = await require(specifier)` reports `unanalyzable` too. `require("vitest").expect` is not a runner. `const { test } = loaded; test.describe("suite", { annotation: { type: "skip" } })` reports that annotation. A namespace lookup of that destructured `test` is not itself a test binding. `import * as pw from "@playwright/test"; const { test: check } = pw; (check as typeof check).describe("suite", { annotation: { type: "skip" } })` still reports that annotation, and `check.skip` is still that skip.

```js
"no-mistakes/test-no-skips": ["error", { testModules: ["./fixtures", "../fixtures", "@app/test"] }]
```

```ts
import { test } from "./fixtures";
import { test as parent } from "../fixtures";
import defaultTest from "./fixtures";

test.skip("configured fixture skip", async () => {});
parent.skip("parent specifier is a separate entry", async () => {});
test("configured annotation skip", { annotation: { type: "skip" } }, async () => {});
defaultTest.skip("default import is not the exported test", async () => {});
```

A fixture module omitted from `testModules` stays silent:

```ts
import { test } from "./fixtures";
test.skip("not reported without testModules", async () => {});
```

## Fix

Remove the modifier or the `skip` / `fixme` declaration annotation and make
the test runnable. If a test needs credentials, provide them in the test
environment and fail setup clearly when required credentials are missing.
Replace timer-based waits with an explicit completion signal or test fixture
barrier. For a known defect, keep an ordinary failing test that records the
behavior to restore; use `todo` only when the team has explicitly allowed it.

A same-file default import of `@playwright/test` is `test`. A string or expression-free template member, and `const { test } = namespace`, are the same binding. Vitest's default import is not a runner, and `import vt from "vitest"; vt.test.skip` is a skip. `import { default as vt } from "vitest"` is that same default: `vt.test.skip` reports and `vt.skip` stays silent. Another file's re-export is not visible here: `import { check } from "./barrel.mjs"` stays unreported when `barrel.mjs` is `export { test as check } from "vitest"` or `export * from "vitest"`. A parameter default such as `function run({ test } = vitest)` is not judged, because the caller can pass a different object.

## Suppression

Use a `no-mistakes` directive for a reviewed exception:

```ts
// no-mistakes-disable-next-line test-no-skips -- covers the documented disabled-account flow
test.skip("disabled account", () => {});
```

`no-mistakes-disable-line` suppresses a finding on that line, and
`no-mistakes-disable-file` opts out the whole file when it appears before the
first code token. Directives accept either `test-no-skips` or
`no-mistakes/test-no-skips` as the rule name and are specific to `no-mistakes`
rules. Prefer removing the modifier when the skip is no longer intentional.
