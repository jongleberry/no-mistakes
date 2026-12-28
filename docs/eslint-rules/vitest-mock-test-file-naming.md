# `no-mistakes/vitest-mock-test-file-naming`

## Why

Module-mocking tests have a different isolation profile. Naming them
`*.mock.test.*` makes that boundary visible during review and test selection.

For `bun:test`, both `mock.module` and module replacements through `vi` require the mock
filename. Plain `mock(fn)` and `vi.fn()` leave the filename alone.

## Disallowed

```ts
// user.test.ts
vi.mock("@app/mail");
```

## Allowed

```ts
// user.mock.test.ts
vi.mock("@app/mail");
```

## Limits

Immutable same-file aliases of `vi` or its runner namespace, and static `vi`
destructuring (``const { [`vi`]: api } = runner``), retain module-mock identity. `const { mock } = runner.vi` also retains the mock method.
Static `vi.mock["call"]` and literal-array ``vi.mock[`apply`]`` wrappers require
the same `.mock.test` filename. `.call` and `.apply` on a mock whose `vi` comes from a non-static `require` report `unanalyzable`. `const api = require(moduleName).vi` and `const { vi: renamed } = sdk` do too. `const mock = vt.vi.mock; mock("./dep")` reports `unanalyzable` in a `.mock.test` file when `vt` comes from a non-static `require`. `const { mock } = api` does too when `api` is `require(moduleName).vi`. `const { mock } = require(moduleName)` does not, and neither does a `let` destructure of that `api`. A `let` or `var` alias of a mock method retains its identity when it has one initialization and no later writes. A later write, a shadowed parameter, or a computed
identifier destructuring key makes the binding ineligible. Rename the file or remove
its module mocking; changing the spelling of the mock does not change isolation.

`import * as v from "vitest"` followed by `v.vi.mock`, a string or expression-free template key, optional chaining, `const { mock } = v.vi`, and one `const` alias are the same module mock. `require("vitest").vitest` and `import { vitest } from "vitest"` are that same utility. `expect` is not. Vitest's default import is not `vi`. `const api = vt` after `import vt from "vitest"` keeps `api.mock` on that exclusion, including `const { mock } = vt` and a nested `const vt = alias` that reuses the outer name. A computed identifier key is not a static method name.

A mock helper imported from another file is not visible here.

```ts
import { installMocks } from "./barrel";
installMocks();
```

`barrel` may call `vi.mock` internally.

## Related rules

- [`module-mock-boundary`](module-mock-boundary.md) controls which internal
  modules a test may mock.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/vitest-mock-test-file-naming.md)
