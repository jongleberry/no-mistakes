# `no-mistakes/vitest-mock-test-file-naming`

## Options

`unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. A
module mock whose `vi` or `jest` binding comes from a non-static `require`
reports `unanalyzable` in a test file instead of deciding the filename.

`import vt = require("vitest"); vt.vi.mock`, a cast `(vi.mock as typeof vi.mock)`,
`(vi as typeof vi).mock`, and `vi["mock" as const]` are module mocks.
`const { expect } = require("vitest"); expect.mock` is not, and neither is `(require("vitest")).expect.mock`. `const { [name as string]: api } = vt` is not `vi`. `const { ["vi" as const]: api } = vt` is. A `*.mock.test.*`
file may contain those mocks. Another file's re-export stays unreported.

## Fix

Rename a test containing `vi.mock` or `vi.doMock` to `*.mock.test.<ext>`, or
remove the `.mock.test` suffix when it no longer mocks a module. `vi.fn` and
`vi.spyOn` alone do not require the suffix.

## Suppression

```ts
// no-mistakes-disable-next-line vitest-mock-test-file-naming -- fixture deliberately checks legacy filename detection
vi.mock("@app/mail");
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names
`vitest-mock-test-file-naming` or `no-mistakes/vitest-mock-test-file-naming`.
Directive-looking string literals do not. Place a line directive on the mock
call that makes the file a module-mocking test. Standard ESLint and Oxlint
disable comments also apply.
