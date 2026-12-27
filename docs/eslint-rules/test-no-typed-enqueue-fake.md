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

## Related rules

- [`module-mock-preserve-exports`](module-mock-preserve-exports.md) checks that permitted module mocks preserve unmodified exports.

A member initializer such as `const vi = require(frameworkName).vi` can produce an advisory for an unresolved enqueue fake. A `typeof` query can also produce the advisory when it reads a stable `let` namespace binding initialized by an unresolved require. The check covers direct export members through stable namespace aliases, including a `const` destructure of the default export or an object-rest binding. Aliases of destructured named exports stay quiet when used as the namespace of a qualified type query. An unresolved behavior-installing `vi.mocked(require(spec).default.enqueue).mockResolvedValue(...)` call reports an advisory, while `.mockClear()` and other non-installing calls stay quiet. Named nested members and computed keys stay quiet.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/test-no-typed-enqueue-fake.md)
