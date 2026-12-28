# `no-mistakes/test-no-typed-enqueue-fake`

## Why

A fake that copies a production enqueue function's type changes with that
function. An explicit argument tuple gives the test its own contract for
inputs such as queue options.

Both `vi.fn<typeof enqueueEmail>()` and `mock<typeof enqueueEmail>()` from `bun:test`
copy the configured enqueue contract.

## What it catches

The rule reports Bun, Vitest and Jest enqueue fakes whose parameter contract is
copied from a configured import:

- Direct or namespace `vi.fn` / `jest.fn` calls typed with `typeof enqueueEmail`,
  `typeof queues.enqueueEmail`, `typeof import("./queue").enqueueEmail`,
  `import("./queue").enqueueEmail`, `typeof import("./queue")["enqueueEmail"]`,
  or `Parameters<...>` of any of those (including inside a function type
  parameter such as
  `vi.fn<(...args: Parameters<typeof enqueueEmail>) => Promise<void>>()`).
- With `singleExportPattern`, a `typeof enqueueEmail` or
  `typeof queue.enqueueEmail` query whose first name the file never binds (an
  ambient declaration) and whose last name matches, in any of the positions
  above. There is no module to check, so this also applies when `moduleGlobs` is
  set. A name the file binds, such as a parameter, a local function or an
  import, is judged by that binding.
- Indexed access types whose literal key matches `singleExportPattern`, directly
  or inside `NonNullable<...>` or `Parameters<...>`, on `type` aliases and
  `interface`s (optional or required properties). When `moduleGlobs` is set, the
  rule follows same-file type aliases, interfaces (including `extends`),
  intersections, nullish unions, and imported/aliased property types to test
  the resolved module against the globs. A same-file hand-written function or
  method signature stays quiet when `moduleGlobs` is set unless it copies a
  function contract from a configured import (`typeof <import>`,
  `typeof ns.member`, `typeof import("./queue").x`, or an imported function type
  inside `Parameters<...>` or `ReturnType<...>`, including inside wrappers such
  as `Promise<Awaited<...>>`). Imported data types (parameter payloads,
  `Promise<EmailResult>`, namespace-qualified payloads, inline
  `import("./queue").EmailPayload`, and same-file aliases of payload types)
  stay quiet. When the property cannot be followed to one module in the same
  file, it matches on the key alone when `singleExportPattern` is configured
  (staying silent and single-file).
- Framework mock wrapper types `Mock<...>` and `MockedFunction<...>` (imported
  from `vitest`, `@jest/globals`, or `jest-mock`, or qualified on a framework
  namespace such as `jest.MockedFunction<typeof enqueueEmail>`) carrying the
  same target type arguments.
- Behavior-installing calls on `vi.mocked(...)` and `jest.mocked(...)`
  (`mockImplementation`, `mockImplementationOnce`, `withImplementation`,
  `mockReturnThis`, `mockReturnValue`, `mockReturnValueOnce`, `mockThrow`,
  `mockThrowOnce`, `mockResolvedValue`, `mockResolvedValueOnce`,
  `mockRejectedValue`, `mockRejectedValueOnce`), including when saved in a
  `const` or chained across `mockClear`, `mockReset`, and `mockName` (one
  report per chain). Bare casts and non-installing calls (`.mock`, `mockClear`,
  `mockReset`, `mockRestore`) stay allowed.
- Both `@typescript-eslint/parser` v6+ (`typeArguments`) and pre-v6
  (`typeParameters`) AST shapes, as well as v8+ (`source`) and pre-v8
  (`argument`) `TSImportType` shapes.

An aliased import matches by the original export name. A local binding that
shadows the import, framework receiver, `Mock`/`MockedFunction`, `Parameters`,
or `NonNullable` stays allowed.

## Out of scope

The rule runs on single-file syntax without a TypeScript type checker, so it
does not follow indirect type aliases (`type Fn = typeof enqueueEmail; vi.fn<Fn>()`),
non-literal or union indexed access keys (`Deps[K]`, `Deps["a" | "b"]`),
nested inline import qualifiers (`typeof import("./queue").group.enqueueEmail`),
object-level mock casts (`vi.mocked(queues).enqueueEmail.mockResolvedValue(...)`),
reassigned `let` bindings holding `vi.mocked(...)`, utility wrappers beyond
`NonNullable` and `Parameters` (such as `Pick`, `Omit`, or `Partial`),
custom non-framework wrapper types, or fakes that declare an explicit argument
tuple while referencing only `ReturnType<typeof enqueueEmail>`.

## Disallowed

```ts
import { vi } from "vitest";
import { enqueueEmail } from "./queue";

const enqueue = vi.fn<typeof enqueueEmail>();
```

## Allowed

```ts
import { vi } from "vitest";

const enqueue =
  vi.fn<(...args: [recipient: string, options: { priority: number }]) => Promise<void>>();
```

## Fix

Give the fake an explicit argument tuple and return type, or call the real
enqueue function with a mocked queue and assert the queue arguments. There is
no autofix because the expected test contract must be chosen by the author.

## Options

Add the rule to your [ESLint or Oxlint config](../eslint-plugin.md). Select
test files with your linter's `files` globs and use a TypeScript parser in ESLint.

- `singleExportPattern` is a regular expression string matched against the
  export name, including `default` for a default import, or the literal key of
  an indexed access type.
- `moduleGlobs` selects literal import specifiers, such as `./queue` or
  `./queues/**`. When both selectors are supplied, the module and export must
  both match. An unbound `typeof` name, or an indexed access whose module
  cannot be followed in the same file, matches on `singleExportPattern` alone;
  with only `moduleGlobs`, both stay quiet. With neither selector, the rule
  reports nothing.
- `unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. A
  behavior-installing `vi.mocked` call or a `vi.fn` whose target comes from a
  non-static `require` reports `unanalyzable`. Indexed access and inline import
  types stay single-file and silent.

Bare `vi.mocked(...)` and `jest.mocked(...)` casts without a behavior-installing call stay allowed. `const vt = require("vitest"); const jobs = require("@example/jobs"); vt.vi.mocked(jobs.enqueue).mockResolvedValue(undefined)`,
a renamed `vi` and `enqueue`, and `import vt = require("vitest")` with
`import jobs = require("@example/jobs")` are the same fake.
`(vi.mocked as typeof vi.mocked)(enqueueJob).mockResolvedValue(undefined)`, `(vi as typeof vi).mocked(enqueueJob).mockResolvedValue(undefined)`,
and `(vi.fn<typeof enqueueJob>)()` are too. A type-only `import type * as V from "vitest"` still recognizes `V.MockedFunction<typeof enqueue>`. A computed key such as `{ ["enqueueTask"]: name }` is not that export. `vi.fn<typeof jobs.enqueue>()` reports `unanalyzable` when `jobs` comes from a non-static `require`, and a suppression on that call silences it. A reassigned destructured `enqueue` or `vi` is not the original binding. `import type * as jobs` resolves `typeof jobs.enqueue`. `(vi.fn<typeof enqueue> as typeof vi.fn)()` keeps that type argument. `const V = require("vitest"); const { vi } = V` is still `vi`. `const V = require(spec); const { vi } = V` reports `unanalyzable` when `spec` is not a static string. `const vi = require("vitest").vi` and `const bound = V.vi` are too. `require("vitest").vi.mocked(enqueue).mockResolvedValue(undefined)` is that fake. `const vi = require("vitest")["vi"]` is not. `vi.fn<(...args: Parameters<typeof jobs.enqueue>) => void>()` reports `unanalyzable` when `jobs` comes from a non-static `require`. A local `type Parameters<T>` is not that utility, so the same type stays quiet. `const enqueue = require("@example/jobs").enqueue` keeps the export name `enqueue`. `const enq = require("@example/jobs")["enqueue"]; vi.mocked(enq).mockResolvedValue(undefined)` is not that fake. `vi.mocked(require("@example/jobs")["enqueue"]).mockResolvedValue(undefined)` is not either. `vi.mocked(require(spec)["enqueue"]).mockResolvedValue(undefined)` stays quiet, while `vi.mocked(require(spec).enqueue).mockResolvedValue(undefined)` still reports `unanalyzable`. `jobs.send` stays quiet when `singleExportPattern` does not match `send`, including that same non-static require. `vi.mocked(require("@example/jobs").enqueue).mockResolvedValue(undefined)` is that fake. `const { vi } = require(spec)` and `require(spec).vi.fn<typeof enqueue>()` report `unanalyzable` when `spec` is not a static string. `const V = require(spec); V.vi.fn<typeof V.enqueue>()` reports `unanalyzable` too. `vi.fn<typeof jobs.group.enqueue>()` stays quiet, because that qualified name stops at `group`. A bare `vi.fn()` from that require stays quiet. `let { enqueue } = require(spec); vi.mocked(enqueue).mockResolvedValue(undefined)` reports `unanalyzable` when `spec` is not a static string. A later write of that binding does not. `vi["mocked"](enqueue).mockResolvedValue(undefined)` is not that fake. `vi.fn<(callback: typeof jobs.enqueue) => void>()` stays quiet when `jobs` comes from a non-static `require`, because that parameter is not `Parameters<typeof …>`. `import { default as V } from "vitest"` is that namespace, so `V.vi.mocked(enqueue).mockResolvedValue(undefined)` is that fake. `import { test as V } from "vitest"` is not, so `V.vi.mocked(enqueue).mockResolvedValue(undefined)` stays quiet.

```js
{
  files: ["**/*.test.ts"],
  rules: {
    "no-mistakes/test-no-typed-enqueue-fake": [
      "error",
      { singleExportPattern: "^enqueue[A-Z]", moduleGlobs: ["./queue"] },
    ],
  },
}
```

## Suppression

Use `no-mistakes-disable-file` at the top of a file,
`no-mistakes-disable-line` on a call, or `no-mistakes-disable-next-line`
immediately above one.

```ts
// no-mistakes-disable-next-line test-no-typed-enqueue-fake -- the adapter test shares the production signature intentionally
const enqueue = vi.fn<typeof enqueueEmail>();
```

## Related rules

- [`module-mock-preserve-exports`](module-mock-preserve-exports.md) checks that permitted module mocks preserve unmodified exports.

A member initializer such as `const vi = require(frameworkName).vi` can produce an advisory for an unresolved enqueue fake. A `typeof` query can also produce the advisory when it reads a stable `let` namespace binding initialized by an unresolved require. The check covers direct export members through stable namespace aliases, including a `const` destructure of the default export or an object-rest binding. Aliases of destructured named exports stay quiet when used as the namespace of a qualified type query. An unresolved behavior-installing `vi.mocked(require(spec).default.enqueue).mockResolvedValue(...)` call reports an advisory, while `.mockClear()` and other non-installing calls stay quiet. Named nested members and computed keys stay quiet.
