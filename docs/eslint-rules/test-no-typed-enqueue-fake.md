# `no-mistakes/test-no-typed-enqueue-fake`

## Why

A fake that copies a production enqueue function's type changes with that
function. An explicit argument tuple gives the test its own contract for
inputs such as queue options.

## What it catches

The rule reports Vitest and Jest enqueue fakes whose parameter contract is
copied from a configured import:

- Direct or namespace `vi.fn` / `jest.fn` calls typed with `typeof enqueueEmail`,
  `typeof queues.enqueueEmail`, or `Parameters<typeof enqueueEmail>` (including
  inside a function type parameter such as
  `vi.fn<(...args: Parameters<typeof enqueueEmail>) => Promise<void>>()`).
- Framework mock wrapper types `Mock<...>` and `MockedFunction<...>` (imported
  from `vitest`, `@jest/globals`, or `jest-mock`, or qualified on a framework
  namespace such as `jest.MockedFunction<typeof enqueueEmail>`) carrying the
  same target type arguments.
- Mock casts `vi.mocked(enqueueEmail)`, `jest.mocked(enqueueEmail)`, and
  `vi.mocked(queues.enqueueEmail)`.
- Both `@typescript-eslint/parser` v6+ (`typeArguments`) and pre-v6
  (`typeParameters`) AST shapes.

An aliased import matches by the original export name. A local binding that
shadows the import, framework receiver, `Mock`/`MockedFunction`, or
`Parameters` stays allowed.

## Out of scope

The rule runs on single-file syntax without a TypeScript type checker, so it
does not follow indirect type aliases (`type Fn = typeof enqueueEmail; vi.fn<Fn>()`),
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

## Related rules

- [`module-mock-preserve-exports`](module-mock-preserve-exports.md) checks that permitted module mocks preserve unmodified exports.

A member initializer such as `const vi = require(frameworkName).vi` can produce an advisory for an unresolved enqueue fake. A `typeof` query can also produce the advisory when it reads a stable `let` namespace binding initialized by an unresolved require. The check covers direct export members through stable namespace aliases, including a `const` destructure of the default export or an object-rest binding. Aliases of destructured named exports stay quiet when used as the namespace of a qualified type query. An unresolved `vi.mocked(require(spec).default.enqueue)` call reports an advisory. Named nested members and computed keys stay quiet.
