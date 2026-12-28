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

The rule also checks `expect` from `bun:test`. For example, `expect(x === undefined ||
typeof x === "object").toBe(true)` can pass when the result is missing.

## Codes

Each shape reports its own ESLint `messageId`:

| Code                     | Needs type info | What it catches                                                                                              |
| ------------------------ | --------------- | ------------------------------------------------------------------------------------------------------------ |
| `nullish-membership`     | no              | `expect([..., null/undefined]).toContain(...)` or `.toContainEqual(...)` mixing nullish and concrete members |
| `nullish-disjunction`    | no              | `expect(x === undefined \|\| ...)` or `x == null` / `typeof x === "undefined"` disjunction asserted true/truthy |
| `constructed-instanceof` | no              | `expect(new ErrorOrSubclass(...)).toBeInstanceOf(Error)` or `expect(new Ctor(...)).toBeInstanceOf(Ctor)` (using `*Error` suffix matching for imported/ambient constructors checked against `Error`) |
| `resolves-not-to-throw`  | no              | `await expect(promise).resolves.not.toThrow()` / `.toThrowError()` on `vitest` imports when not resolving to a function or constructed `new ...` value (and primitive-literal resolutions under `@jest/globals`, `@playwright/test`, or global `expect`) |
| `same-call`              | no              | `expect(fn(args)).toBe/toEqual/toStrictEqual(fn(args))` with identical callee and pure arguments             |

### Per-code examples

#### `nullish-membership`

```ts
// Disallowed: mixing null or undefined with concrete values lets missing results pass
expect([bannedUser.id, null]).toContain(result.sourceUserId);

// Allowed (near-miss): concrete options only, non-nullish literal target, or nullish-only absence check
expect([bannedUser.id, otherUser.id]).toContain(result.sourceUserId);
expect([first.name, second.name, null]).toContain("alice");
expect([null, undefined]).toContain(result.sourceUserId);

// Fix: assert the expected value directly
expect(result.sourceUserId).toBe(bannedUser.id);

// Suppression:
// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- transition allows null sourceUserId
expect([bannedUser.id, null]).toContain(result.sourceUserId);
```

#### `nullish-disjunction`

```ts
// Disallowed: passes whenever x is undefined or null
expect(x === undefined || typeof x === "object").toBe(true);

// Allowed (near-miss): concrete alternatives, or checking only for null and undefined
expect(x === "a" || x === "b").toBe(true);
expect(x === undefined || x === null).toBe(true);

// Fix: assert the expected value or require presence explicitly
expect(x).not.toBeNull();
expect(typeof x).toBe("object");

// Suppression:
// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- optional field in legacy payload
expect(x === undefined || typeof x === "object").toBe(true);
```

#### `constructed-instanceof`

```ts
// Disallowed: local constructors or *Error subclasses checked directly after `new`
expect(new CrawlerTimeoutError("https://example.com")).toBeInstanceOf(Error);
expect(new LocalWrapper("x")).toBeInstanceOf(LocalWrapper);

// Allowed (near-miss): calling code under test, or a plain un-subclassed class without *Error suffix checked against Error
// Note: imported or ambient constructors checked against global `Error` match by built-in name or `*Error` suffix.
expect(parseFailure()).toBeInstanceOf(Error);
expect(new PlainError()).toBeInstanceOf(Error);

// Fix: assert on the code under test or check the error properties/outcome
await expect(crawl("https://example.com")).rejects.toBeInstanceOf(CrawlerTimeoutError);

// Suppression:
// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- legacy constructor smoke check
expect(new CrawlerTimeoutError("https://example.com")).toBeInstanceOf(Error);
```

#### `resolves-not-to-throw`

```ts
// Disallowed (`vitest` import): not.toThrow() on a resolved non-function value only checks resolution
await expect(invalidate(ids)).resolves.not.toThrow();

// Disallowed (`@jest/globals` or unimported global `expect`): resolved primitive literals never fail `.not.toThrow()`
await expect(Promise.resolve("ok")).resolves.not.toThrow();

// Allowed (near-miss): asserting on the resolved value, rejection, resolved function,
// synthetic `new ...` (such as `Promise.resolve(new Error("unexpected"))`), or arbitrary calls under Jest/global `expect`
await expect(invalidate(ids)).resolves.toBeUndefined();
await expect(Promise.resolve(() => work())).resolves.not.toThrow();
await expect(Promise.resolve(new Error("unexpected"))).resolves.not.toThrow();

// Fix: assert on the resolved value or side effect
await expect(invalidate(ids)).resolves.toBeUndefined();

// Suppression:
// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- legacy smoke check
await expect(invalidate(ids)).resolves.not.toThrow();
```

#### `same-call`

```ts
// Disallowed: compares the same call against itself
expect(getStripeClient()).toBe(getStripeClient());

// Allowed (near-miss): distinct arguments, distinct callees, or negated fresh-instance checks
expect(getItem(0)).toBe(getItem(1));
expect(getStripeClient()).not.toBe(getStripeClient());

// Fix: compare against an independent expected value
expect(getStripeClient()).toBe(expectedClient);

// Suppression:
// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- verifies singleton memoization
expect(getStripeClient()).toBe(getStripeClient());
```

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

## Fix

Assert the concrete expected value directly, assert on the code under test or
resolved value instead of `.resolves.not.toThrow()` / constructed
`toBeInstanceOf`, or compare a call against an independent expected value
instead of repeating the same call.

## Options

Enable this opt-in rule with `"no-mistakes/test-no-nullish-tolerant-assertion": "error"`.
This rule has no options. It is disabled by default in both presets and reports
identically under ESLint and Oxlint without TypeScript type information.

## Suppression

Line and file suppressions require a non-empty reason after `--`. A disable
comment without `-- <reason>` does not suppress the finding.

```ts
import { expect } from "vitest";

// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- transition allows null sourceUserId
expect([bannedUser.id, null]).toContain(result.sourceUserId);

expect(x === undefined || typeof x === "object").toBe(true); // no-mistakes-disable-line test-no-nullish-tolerant-assertion -- optional field in legacy payload
```

File-level suppression works at the top of the file with a reason:

```ts
// no-mistakes-disable-file test-no-nullish-tolerant-assertion -- legacy nullable contract suite
```

## Related rules

- [`test-no-unfailable-assertion`](test-no-unfailable-assertion.md) rejects assertions that cannot fail for any input.
- [`test-no-error-message-matching`](test-no-error-message-matching.md) asserts structured error contracts instead of message text.
- [`test-no-skips`](test-no-skips.md) prevents silent test skips from hiding failures.
