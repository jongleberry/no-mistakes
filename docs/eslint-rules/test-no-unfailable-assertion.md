# `no-mistakes/test-no-unfailable-assertion`

## Why

An assertion that passes for every possible input gives false confidence: it
cannot detect a defect in the code under test. Common shapes include checking
`toBeDefined()` on a value whose TypeScript type excludes `undefined` (such as
`queryByText()` returning `HTMLElement | null`), comparing a value to itself,
checking `toBeTruthy()` on an object or function, wrapping a throwing Testing
Library `getBy*` query in `toBeDefined()` or `.not.toBeNull()`, discarding a
Playwright `Locator` without asserting on it, or guarding a `!.` / `?.`
dereference with an extra `toBeDefined()`.

This rule is opt-in and disabled by default in both presets.

## Codes and severity

Each shape reports its own ESLint `messageId`, and each code's severity
(`"error"`, `"advisory"`, or `"off"`) is configurable through the `severities`
option:

| Code                 | Default severity | Needs type info | What it catches                                                                                                         |
| -------------------- | ---------------- | --------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `defined-by-type`     | error            | yes             | `expect(x).toBeDefined()` or `.not.toBeUndefined()` when the type of `x` excludes `undefined`                           |
| `same-value`          | error            | no              | `expect(<literal or const literal>)` against literals, or `expect(x).toBe/toEqual/toStrictEqual(x)`                     |
| `truthy-by-type`      | error            | yes             | `expect(x).toBeTruthy()` or `.not.toBeFalsy()` when the type of `x` is always truthy                                    |
| `non-negative-bound`  | error            | no              | `expect(x.length)` or `expect(x.size)` with `.toBeGreaterThanOrEqual(0)`, `.toBeGreaterThan(-1)`, `.not.toBeLessThan(0)`, or `.not.toBeLessThanOrEqual(-1)` |
| `render-container-in-document` | error            | no              | `expect(container).toBeInTheDocument()` (or defined/truthy check) on a default Testing Library `render()` container   |
| `null-returning-query`         | error            | no              | `expect(document.querySelector(...))` or `screen.queryBy*(...)` checked with `.toBeDefined()` or `.not.toBeUndefined()`   |
| `throwing-query`               | advisory         | no              | `expect(getBy*(...))` / `getAllBy*` / `findBy*` / `findAllBy*` with `.toBeDefined()` / `.not.toBeUndefined()` / `.not.toBeNull()` / `.toBeTruthy()` / `.not.toBeFalsy()` |
| `discarded-locator`   | advisory         | yes             | Expression statement creating a Playwright `Locator` or `FrameLocator` and discarding it                                |
| `defined-then-deref`  | advisory         | no              | `expect(x).toBeDefined()` followed in the same block by an assertion dereferencing `x!.` or `x?.`                       |

When TypeScript parser services (`parserOptions.projectService` or `project`)
are unavailable, or `strictNullChecks` is disabled, the type-based codes are
skipped rather than guessed. Shapes that do not need types (`same-value`,
`non-negative-bound`, `render-container-in-document`, `null-returning-query`,
`throwing-query`, and `defined-then-deref`) still run in untyped ESLint and
Oxlint configurations. Oxlint does **not** expose TypeScript parser services to
JS plugins even when `--type-aware` is passed (see [Oxlint support](#oxlint-support)).
Types containing `any` or `unknown` are never reported by
`defined-by-type` or `truthy-by-type`. Likewise, under typed ESLint with
`strictNullChecks`, `null-returning-query` stays quiet when the inferred return
type is `any`, `unknown`, or admits `undefined`. Without `noUncheckedIndexedAccess`,
computed element lookups on arrays, tuples, or index-signature objects (such as
`items[i]` or `record[key]`) are skipped by `defined-by-type` and
`truthy-by-type` because they can evaluate to `undefined` at runtime. Single-file
import matching resolves `expect` from `vitest`, `@jest/globals`,
`@playwright/test`, or the global, and Testing Library queries from
`@testing-library/*` (custom local `test-utils` re-exports are outside current
single-file scope).

## Disallowed

```ts
import { expect } from "vitest";
import { screen } from "@testing-library/react";

const expected = "ready";
expect(expected).toBe("ready");
expect(result.id).toBe(result.id);
expect(screen.getByText("Save")).not.toBeNull();

expect(user).toBeDefined();
expect(user!.name).toBe("Alice");
```

## Allowed

```ts
import { expect } from "vitest";
import { screen } from "@testing-library/react";

let current = "init";
const before = current;
current = nextName();
expect(current).toBe(before);

expect(screen.getByText("Save")).toHaveTextContent("Save");
expect(screen.queryByText("Missing")).not.toBeNull();
expect(user).toBeDefined();
expect(user?.nickname).toBeUndefined();
```

## Oxlint support

Oxlint does not expose the TypeScript checker to JavaScript plugins.
Type-dependent findings therefore require ESLint with type information.
Syntax-only findings remain available in both linters.

## Overlap with Oxlint Jest and Vitest plugins

Oxlint ships `jest/no-restricted-matchers`, `vitest/no-restricted-matchers`,
`jest/expect-expect`, and `vitest/expect-expect`. They overlap only partially:

- **`jest/no-restricted-matchers` and `vitest/no-restricted-matchers`** ban
  configured matcher or modifier prefixes unconditionally on every `expect`
  chain (matching from the start of the chain, so `"not.toBeUndefined"` and
  `"not.toBeNull"` must be listed separately from `"toBeDefined"`). Banning
  `"toBeDefined"`, `"not.toBeUndefined"`, `"not.toBeNull"`, `"toBeTruthy"`, and
  `"not.toBeFalsy"` catches `defined-by-type`, `truthy-by-type`,
  `throwing-query`, and the `toBeDefined` half of `defined-then-deref`, but
  because it is not type-aware it also rejects legitimate assertions on
  `T | undefined` or `T | null` values (such as `expect(queryByText("x")).not.toBeNull()`).
  It does not catch `same-value` (`expect(x).toBe(x)` or
  `expect("ok").toBe("ok")`) or `discarded-locator`, and it provides no
  `jest-dom`-aware autofix.
- **`jest/expect-expect` and `vitest/expect-expect`** require at least one call
  to a configured assertion function (`assertFunctionNames`, defaulting to
  `["expect"]` in Jest and `["expect", "expectTypeOf", "assert", "assertType"]`
  in Vitest) inside each test block. That catches a test whose only body is a
  discarded Playwright locator, because no assertion function was called at
  all. It does not catch a discarded locator in a test that also has another
  `expect(...)` call, and it does not check whether an `expect(...)` call can
  fail (Oxlint's own `jest/expect-expect` documentation uses
  `expect(true).toBe(true)` as passing code).

## Related rules

- [`playwright-no-voided-locator`](playwright-no-voided-locator.md) reports discarded Playwright locators through file-local bindings without type information.
- [`test-no-nullish-tolerant-assertion`](test-no-nullish-tolerant-assertion.md) flags nullish-tolerant fallbacks (`nullish-membership`, `nullish-disjunction`), `constructed-instanceof`, `resolves-not-to-throw`, and `same-call`.
- [`test-no-error-message-matching`](test-no-error-message-matching.md) asserts structured error contracts instead of message text.
- [`test-no-skips`](test-no-skips.md) prevents silent test skips from hiding failures.
- [`test-no-wall-time-assertions`](test-no-wall-time-assertions.md) replaces nondeterministic wall-time assertions.
