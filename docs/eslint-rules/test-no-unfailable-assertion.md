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
| `nullish-membership`  | error            | no              | `expect([..., null/undefined]).toContain(...)` or `.toContainEqual(...)` mixing nullish and concrete members            |
| `nullish-disjunction`          | error            | no              | `expect(x === undefined \|\| ...)` or `x == null` / `typeof x === "undefined"` disjunction asserted true/truthy         |
| `render-container-in-document` | error            | no              | `expect(container).toBeInTheDocument()` (or defined/truthy check) on a default Testing Library `render()` container   |
| `null-returning-query`         | error            | no              | `expect(document.querySelector(...))` or `screen.queryBy*(...)` checked with `.toBeDefined()` or `.not.toBeUndefined()`   |
| `constructed-instanceof`       | error            | no              | `expect(new ErrorOrSubclass(...)).toBeInstanceOf(Error)` or `expect(new Ctor(...)).toBeInstanceOf(Ctor)` (using `*Error` suffix matching for imported/ambient constructors checked against `Error`) |
| `resolves-not-to-throw`        | error            | no              | `await expect(promise).resolves.not.toThrow()` / `.toThrowError()` on `vitest` imports when not resolving to a function or constructed `new ...` value (and primitive-literal resolutions under `@jest/globals`, `@playwright/test`, or global `expect`) |
| `same-call`                    | advisory         | no              | `expect(fn(args)).toBe/toEqual/toStrictEqual(fn(args))` with identical callee and pure arguments                          |
| `throwing-query`               | advisory         | no              | `expect(getBy*(...))` / `getAllBy*` / `findBy*` / `findAllBy*` with `.toBeDefined()` / `.not.toBeUndefined()` / `.not.toBeNull()` / `.toBeTruthy()` / `.not.toBeFalsy()` |
| `discarded-locator`   | advisory         | yes             | Expression statement creating a Playwright `Locator` or `FrameLocator` and discarding it                                |
| `defined-then-deref`  | advisory         | no              | `expect(x).toBeDefined()` followed in the same block by an assertion dereferencing `x!.` or `x?.`                       |

When TypeScript parser services (`parserOptions.projectService` or `project`)
are unavailable, or `strictNullChecks` is disabled, the type-based codes are
skipped rather than guessed. Shapes that do not need types (`same-value`,
`non-negative-bound`, `nullish-membership`, `nullish-disjunction`,
`render-container-in-document`, `null-returning-query`,
`constructed-instanceof`, `resolves-not-to-throw`, `same-call`,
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

### Per-code examples, fixes, and suppressions

#### `defined-by-type`

```ts
// Disallowed (with TypeScript type info): getUserId returns string, name is string
expect(getUserId()).toBeDefined();
expect(name).not.toBeUndefined();

// Fix: assert on nullability or concrete content
expect(user?.nickname).toBeDefined();
expect(name).toBe("Alice");

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- contract check for untyped JS caller
expect(name).toBeDefined();
```

#### `same-value`

```ts
// Disallowed:
expect("ok").toBe("ok");
expect(user.id).toEqual(user.id);

// Fix: compare actual output against an independent expected value
expect(result.status).toBe("ok");
expect(updatedUser.id).toEqual(expectedId);

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- smoke test for custom matcher
expect(value).toBe(value);
```

#### `truthy-by-type`

```ts
// Disallowed (with TypeScript type info): User, functions, arrays, and tuples are always truthy
expect(user).toBeTruthy();
expect([1, 2]).toBeTruthy();

// Fix: assert on a specific property, length, or behavior
expect(user.active).toBe(true);
expect(items).toEqual([1, 2]);

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- legacy assertion under migration
expect(user).toBeTruthy();
```

#### `non-negative-bound`

```ts
// Disallowed: length and size are always >= 0
expect(result.matches.length).toBeGreaterThanOrEqual(0);
expect(items.size).not.toBeLessThan(0);

// Allowed (near-miss): a positive bound or optional chain can fail
expect(result.matches.length).toBeGreaterThanOrEqual(1);
expect(result.matches?.length).toBeGreaterThanOrEqual(0);

// Fix: assert a positive bound or exact count
expect(result.matches.length).toBeGreaterThan(0);

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- legacy contract check
expect(result.matches.length).toBeGreaterThanOrEqual(0);
```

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
// no-mistakes-disable-next-line test-no-unfailable-assertion -- transition allows null sourceUserId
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
expect(typeof x).toBe("object");

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- optional field in legacy payload
expect(x === undefined || typeof x === "object").toBe(true);
```

#### `render-container-in-document`

```ts
// Disallowed: render() always attaches container unless a custom container option is passed
const { container } = render(<Loading />);
expect(container).toBeInTheDocument();

// Allowed (near-miss): asserting on child nodes, content, or custom detached containers
expect(container.firstChild).toBeInTheDocument();
const { container: detached } = render(<Loading />, { container: customEl });
expect(detached).toBeInTheDocument();

// Fix: assert on rendered child elements or visible text
expect(screen.getByRole("status")).toBeInTheDocument();

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- verifies custom mount container
expect(container).toBeInTheDocument();
```

#### `null-returning-query`

```ts
// Disallowed: single-element lookups return null, and collection lookups return arrays/collections (never undefined)
expect(document.querySelector("img")).toBeDefined();
expect(screen.queryByText("Save")).not.toBeUndefined();
expect(screen.queryAllByText("Save")).not.toBeUndefined();

// Allowed (near-miss): checking for null on single-element queries, checking length on collections, optional chaining, or Array.prototype.find
expect(document.querySelector("img")).not.toBeNull();
expect(screen.queryAllByText("Save")).toHaveLength(1);
expect(rootEl?.querySelector("img")).toBeDefined();
expect(items.find((item) => item.id === 1)).toBeDefined();

// Note: under typed ESLint with `strictNullChecks`, `null-returning-query` stays quiet
// when the inferred result type is `any`, `unknown`, or admits `undefined`.

// Fix: assert non-nullability on single-element queries, or length / concrete items on collection queries
expect(document.querySelector("img")).not.toBeNull();
expect(screen.queryByText("Save")).toBeInTheDocument();
expect(screen.queryAllByText("Save")).toHaveLength(1);

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- legacy DOM query smoke check
expect(document.querySelector("img")).toBeDefined();
```

#### `constructed-instanceof`

```ts
// Disallowed: constructing an Error subclass directly guarantees instanceof Error
expect(new CrawlerTimeoutError("https://example.com")).toBeInstanceOf(Error);

// Allowed (near-miss): checking a call result or a plain class without extends Error
// Note: imported or ambient constructors checked against global `Error` match by built-in name or `*Error` suffix.
expect(parseFailure()).toBeInstanceOf(Error);
expect(new PlainError()).toBeInstanceOf(Error);

// Fix: assert on the code under test or check the error properties/outcome
await expect(crawl("https://example.com")).rejects.toBeInstanceOf(CrawlerTimeoutError);

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- legacy constructor smoke check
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
// no-mistakes-disable-next-line test-no-unfailable-assertion -- legacy smoke check
await expect(invalidate(ids)).resolves.not.toThrow();
```

#### `same-call`

```ts
// Disallowed (advisory): compares the same call against itself
expect(getStripeClient()).toBe(getStripeClient());

// Allowed (near-miss): distinct arguments, distinct callees, or negated fresh-instance checks
expect(getItem(0)).toBe(getItem(1));
expect(getStripeClient()).not.toBe(getStripeClient());

// Fix: compare against an independent expected value
expect(getStripeClient()).toBe(expectedClient);

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- verifies singleton memoization
expect(getStripeClient()).toBe(getStripeClient());
```

#### `throwing-query`

```ts
// Disallowed: getBy* / getAllBy* / findBy* / findAllBy* already throw when missing
expect(screen.getByText("Save")).toBeDefined();
expect(screen.getByText("Save")).not.toBeNull();
expect(await screen.findByText("Loaded")).toBeTruthy();

// Fix: assert on visible text, attributes, or state (or use the autofix)
expect(screen.getByText("Save")).toHaveTextContent("Save");
expect(screen.getByText("Save")).toBeInTheDocument();

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- presence-only smoke test
expect(screen.getByText("Save")).toBeDefined();
```

#### `discarded-locator`

```ts
// Disallowed (with TypeScript type info): creates a Locator without waiting or asserting
page.locator(".save");
void page.getByTestId("submit");

// Fix: await an assertion or action on the locator
await expect(page.getByTestId("submit")).toBeVisible();
await page.locator(".save").click();

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- locator construction benchmark
void page.getByTestId("submit");
```

#### `defined-then-deref`

```ts
// Disallowed: the second assertion already fails if user is undefined
expect(user).toBeDefined();
expect(user!.name).toBe("Alice");

// Fix: assert directly or narrow with an explicit guard
expect(user?.name).toBe("Alice");

// Suppression:
// no-mistakes-disable-next-line test-no-unfailable-assertion -- report missing user separately from name mismatch
expect(user).toBeDefined();
expect(user!.name).toBe("Alice");
```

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

## Fix

Replace existence-only or self-referential assertions with assertions on the
concrete value, state, or side effect that a defect would change. For
Playwright locators, `await` an `expect(locator)` assertion or an action on the
locator instead of discarding it.

### Autofix for `throwing-query`

`throwing-query` provides a standard autofix (not an editor suggestion) that
applies under both `eslint --fix` and `oxlint --fix` (including
`oxlint --type-aware --fix`):

- When `@testing-library/jest-dom` matchers are available — imported in the
  file, imported in a configured Vitest/Jest `setupFiles` /
  `setupFilesAfterEnv` file (or listed directly in those config fields), or
  declared via `jestDomSetup: true` — single-element `getBy*` and `findBy*`
  assertions (including variable-bound queries such as
  `const btn = screen.getByRole("button"); expect(btn).toBeDefined();`) rewrite
  their matcher to `.toBeInTheDocument()`.
- Otherwise, the autofix drops the `expect(...)` wrapper and keeps only the
  direct query call (`expect(screen.getByText("Save")).toBeDefined();` becomes
  `screen.getByText("Save");`).
- Without `jest-dom`, variable-bound queries (`const btn = screen.getByRole("button"); expect(btn).toBeDefined();`)
  are reported **without a fix**, because dropping `expect(...)` around a
  variable would leave a no-op expression statement. If your suite registers
  `jest-dom` through a composed Vitest/Jest config (or across a nested
  `package.json` boundary where config auto-detection stops), set
  `"jestDomSetup": true` so both ESLint and `oxlint --fix` rewrite direct and
  variable-bound assertions to `.toBeInTheDocument()`.
- `getAllBy*` and `findAllBy*` never rewrite to `.toBeInTheDocument()` because
  that matcher accepts a single element; they always drop the `expect(...)`
  wrapper instead (for direct calls).
- `findBy*` and `findAllBy*` autofixes always preserve or insert `await` so a
  fix never leaves a floating promise. When the enclosing function is not
  `async`, the finding is reported without a fix.

### Local query and expect helpers

Presence assertions using a relative import for a Testing Library query, a
query container such as `screen` or the result of `setup()`, or an `expect`
wrapper can report the `unanalyzable` advisory. This includes named and
default relative imports used as the wrapper for a known throwing query,
as well as an `expect` returned by `makeExpect()` or a framework `.extend()`
call. Direct relative queries use the standard Testing Library method names.
A definite type diagnostic takes precedence over the advisory. Use direct
Testing Library and framework imports to enable static verification and
autofixes.

## Options

The rule is disabled by default in both presets.

- `jestDomSetup` explicitly declares whether the test runner registered
  jest-dom matchers. Set it to `true` for files covered by a composed config
  that supplies the setup indirectly. Set it to `false` to use the
  query-only fix where that registration is unavailable. When omitted, the
  rule checks for direct imports and setup files.

- `severities` maps any subset of the diagnostic codes (`defined-by-type`,
  `same-value`, `truthy-by-type`, `non-negative-bound`, `nullish-membership`,
  `nullish-disjunction`, `render-container-in-document`, `null-returning-query`,
  `constructed-instanceof`, `resolves-not-to-throw`, `same-call`,
  `throwing-query`, `unanalyzable`, `discarded-locator`,
  `defined-then-deref`) to `"error"`, `"advisory"`, or `"off"`. Defaults are
  `"error"` for `defined-by-type`, `same-value`, `truthy-by-type`,
  `non-negative-bound`, `nullish-membership`, `nullish-disjunction`,
  `render-container-in-document`, `null-returning-query`,
  `constructed-instanceof`, and `resolves-not-to-throw`, and `"advisory"` for
  `same-call`, `throwing-query`, `unanalyzable`, `discarded-locator`, and
  `defined-then-deref`.
- `report` defaults to `"all"`. Set it to `"error"` or `"advisory"` to emit
  only codes at that configured severity. In ESLint flat config, two matching
  config objects using the same rule ID override rather than merge (the later
  entry replaces the earlier one); to run both report groups together, register
  the plugin under distinct aliases (for example `"no-mistakes"` and
  `"no-mistakes-advisory"`) or run two separate lint passes.

```json
{
  "rules": {
    "no-mistakes/test-no-unfailable-assertion": [
      "error",
      {
        "severities": {
          "throwing-query": "error"
        },
        "report": "error"
      }
    ]
  }
}
```

## Suppression

Line and file suppressions require a non-empty reason after `--`. A disable
comment without `-- <reason>` does not suppress the finding.

```ts
import { expect } from "vitest";

// no-mistakes-disable-next-line test-no-unfailable-assertion -- verifies custom matcher identity
expect(value).toBe(value);
```

File-level suppression works at the top of the file with a reason:

```ts
// no-mistakes-disable-file test-no-unfailable-assertion -- legacy assertion harness
```

## Oxlint support

Oxlint runs JS plugins with an empty `sourceCode.parserServices` object even
when `--type-aware` is passed (`--type-aware` powers Oxlint's built-in Rust
rules, not JS plugins). Because no TypeScript `Program` or `TypeChecker` is
exposed to JS plugins:

- **Active under Oxlint:** syntactic and binding-based codes (`same-value`,
  `non-negative-bound`, `nullish-membership`, `nullish-disjunction`,
  `render-container-in-document`, `null-returning-query`,
  `constructed-instanceof`, `resolves-not-to-throw`, `same-call`,
  `throwing-query`, `defined-then-deref`, and `unanalyzable`), plus the
  `throwing-query` autofix under `oxlint --fix` / `oxlint --type-aware --fix`.
- **Inactive under Oxlint:** type-based codes (`defined-by-type`,
  `truthy-by-type`, and `discarded-locator`). They are skipped rather than
  guessed.
- **Once-per-run notice:** when at least one type-based code remains enabled
  under Oxlint, the rule writes one notice line to `stderr` per run so
  consumers are not left thinking those codes are enforced. To silence the
  notice in a syntactic-only Oxlint config, set those three codes to `"off"` in
  `severities`:

```json
{
  "jsPlugins": ["eslint-plugin-no-mistakes"],
  "rules": {
    "no-mistakes/test-no-unfailable-assertion": [
      "error",
      {
        "jestDomSetup": true,
        "severities": {
          "defined-by-type": "off",
          "truthy-by-type": "off",
          "discarded-locator": "off"
        }
      }
    ]
  }
}
```

### Running the type-based codes alongside Oxlint

To enforce `defined-by-type`, `truthy-by-type`, and `discarded-locator`, run a
focused typed ESLint pass over your test files using
`@typescript-eslint/parser` with `parserOptions.projectService: true` and
`strict` (or `strictNullChecks`) enabled in `tsconfig.json`:

```js
import tsParser from "@typescript-eslint/parser";
import noMistakes from "eslint-plugin-no-mistakes";

export default [
  {
    files: ["**/*.test.{ts,mts,tsx}"],
    languageOptions: {
      parser: tsParser,
      parserOptions: { projectService: true },
    },
    plugins: { "no-mistakes": noMistakes },
    rules: {
      "no-mistakes/test-no-unfailable-assertion": "error",
    },
  },
];
```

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
- [`test-no-error-message-matching`](test-no-error-message-matching.md) asserts structured error contracts instead of message text.
- [`test-no-skips`](test-no-skips.md) prevents silent test skips from hiding failures.
- [`test-no-wall-time-assertions`](test-no-wall-time-assertions.md) replaces nondeterministic wall-time assertions.
