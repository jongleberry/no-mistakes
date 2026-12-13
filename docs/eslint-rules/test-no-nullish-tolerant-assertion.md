# `no-mistakes/test-no-nullish-tolerant-assertion`

## Why

Assertions that tolerate `null`/`undefined` fallbacks or rely on heuristic
syntactic patterns (`constructed-instanceof`, `resolves-not-to-throw`, and
`same-call`) can still pass or fail depending on runtime values or test helper
behavior, unlike truly unfailable checks in
[`test-no-unfailable-assertion`](test-no-unfailable-assertion.md). Moving them
into a separate opt-in rule keeps `test-no-unfailable-assertion` focused on
assertions that cannot fail and lets teams adopt these weak-contract checks
when ready.

This rule is opt-in and disabled by default in both presets.

## Codes

Each shape reports its own ESLint `messageId`:

| Code                     | Needs type info | What it catches                                                                                              |
| ------------------------ | --------------- | ------------------------------------------------------------------------------------------------------------ |
| `nullish-membership`     | no              | `expect([..., null/undefined]).toContain(...)` or `.toContainEqual(...)` mixing nullish and concrete members |
| `nullish-disjunction`    | no              | `expect(x === undefined \|\| ...)` or `x == null` / `typeof x === "undefined"` disjunction asserted true/truthy |
| `constructed-instanceof` | no              | `expect(new ErrorOrSubclass(...)).toBeInstanceOf(Error)` or `expect(new Ctor(...)).toBeInstanceOf(Ctor)` (using `*Error` suffix matching for imported/ambient constructors checked against `Error`) |
| `resolves-not-to-throw`  | no              | `await expect(promise).resolves.not.toThrow()` / `.toThrowError()` on `vitest` imports when not resolving to a function or constructed `new ...` value (and primitive-literal resolutions under `@jest/globals`, `@playwright/test`, or global `expect`) |
| `same-call`              | no              | `expect(fn(args)).toBe/toEqual/toStrictEqual(fn(args))` with identical callee and pure arguments             |

## Disallowed

```ts
import { expect } from "vitest";

declare const bannedUser: { id: string };
declare const result: { sourceUserId: string | null | undefined };
declare const x: unknown;
declare function getStripeClient(): object;
declare function invalidate(ids: string[]): Promise<void>;
declare const ids: string[];

export async function checks() {
  expect([bannedUser.id, null]).toContain(result.sourceUserId);
  expect(x === undefined || typeof x === "object").toBe(true);
  expect(new Error("boom")).toBeInstanceOf(Error);
  await expect(invalidate(ids)).resolves.not.toThrow();
  expect(getStripeClient()).toBe(getStripeClient());
}
```

## Allowed

```ts
import { expect } from "vitest";

declare const bannedUser: { id: string };
declare const otherUser: { id: string };
declare const first: { name: string | null };
declare const second: { name: string | null };
declare const result: { sourceUserId: string | null | undefined };
declare const x: unknown;
declare function getItem(index: number): string;
declare function getStripeClient(): object;
declare function invalidate(ids: string[]): Promise<void>;
declare const ids: string[];

export async function checks() {
  expect([bannedUser.id, otherUser.id]).toContain(result.sourceUserId);
  expect([first.name, second.name, null]).toContain("alice");
  expect([null, undefined]).toContain(result.sourceUserId);
  expect(x === undefined || x === null).toBe(true);
  expect(x === "a" || x === "b").toBe(true);
  await expect(invalidate(ids)).resolves.toBeUndefined();
  expect(getItem(0)).toBe(getItem(1));
  expect(getStripeClient()).not.toBe(getStripeClient());
}
```

## Related rules

- [`test-no-unfailable-assertion`](test-no-unfailable-assertion.md) rejects assertions that cannot fail for any input.
- [`test-no-error-message-matching`](test-no-error-message-matching.md) asserts structured error contracts instead of message text.
- [`test-no-skips`](test-no-skips.md) prevents silent test skips from hiding failures.
