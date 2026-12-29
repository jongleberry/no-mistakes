# `no-mistakes/test-no-unfailable-assertion`

## Why

For Bun assertions, a neighboring Vitest or Jest setup file cannot establish that a DOM matcher is available. The query suggestion relies on the current file or an explicit setting.

An assertion that passes for every possible input gives false confidence: it
cannot detect a defect in the code under test. Common shapes include checking
`toBeDefined()` on a value whose TypeScript type excludes `undefined` (such as
`queryByText()` returning `HTMLElement | null`), comparing a value to itself,
checking `toBeTruthy()` on an object or function, wrapping a throwing Testing
Library `getBy*` query in `toBeDefined()` or `.not.toBeNull()`, discarding a
Playwright `Locator` without asserting on it, or guarding a `!.` / `?.`
dereference with an extra `toBeDefined()`.

This rule is opt-in and disabled by default in both presets.

An assertion such as `expect(screen.getByText("ready")).toBeDefined()` is equally
redundant with `expect` from `bun:test`. The query already throws when the element is
absent.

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

For primitive constants, only a known passing result reports. For example,
`expect(1).not.toBe(2)` always passes. The rule skips `expect(1).toBe(2)`
and `expect(1).not.toBe(1)`, which can test how a runner handles failure.

The rule compares repeated `+`, logical, conditional, template (with substitutions) and unary (`-`, `+`, `!`, `~`, `typeof`, `void`) expressions when every leaf is a primitive literal or a constant bound to one. `await name` on both sides reports for one plain name; inside another expression it counts only when that name is such a constant. Calls, `new`, tagged templates, updates, assignments and property reads inside these forms are not reported. A lazy thenable held in a name, such as a query builder, runs again on every `await`, so suppress an intentional determinism check. Assert an independently known result instead.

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

#### `throwing-query`

```ts
// Disallowed: getBy* / getAllBy* / findBy* / findAllBy* already throw when missing
expect(screen.getByText("Save")).toBeDefined();
expect(screen.getByText("Save")).not.toBeNull();
expect(await screen.findByText("Loaded")).toBeTruthy();

// Fix: assert on visible text, attributes, or state (or review the suggestion)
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
const key = "id";
expect(expected).toBe("ready");
expect(result.id).toBe(result.id);
expect(result[key]).toBe(result[key]); // key is a const
expect(count > 0).toBe(count > 0);
expect(screen.getByText("Save")).not.toBeNull();

expect(user).toBeDefined();
expect(user!.name).toBe("Alice");
```

## Allowed

```ts
import { expect } from "vitest";
import { screen } from "@testing-library/react";

expect(() => expect(1).toBe(2)).toThrow();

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

### Suggestions for `throwing-query`

Select the edit explicitly in an ESLint editor. Both `eslint --fix` and
`oxlint --fix` leave assertions unchanged, including in type-aware runs.
Before removing an assertion, check the runner's assertion policy, unused
imports and whether a test double can return `undefined`. Choose
`toBeInTheDocument()` only when the element must be attached. A query
scoped to a detached container can succeed without document membership.

- When `@testing-library/jest-dom` matchers are available — imported in the
  file, imported in a configured Vitest/Jest `setupFiles` /
  `setupFilesAfterEnv` file (or listed directly in those config fields), or
  declared via `jestDomSetup: true` — single-element `getBy*` and `findBy*`
  assertions (including variable-bound queries such as
  `const btn = screen.getByRole("button"); expect(btn).toBeDefined();`) can change
  their matcher to `.toBeInTheDocument()`.
- The rule withholds suggestions that remove an assertion in locally referenced or
  exported helpers, methods, class fields, assigned functions and callbacks
  passed to unrecognized calls. A local `test` wrapper or custom `forEach`
  can retain a callback. Only a direct array literal gets the `forEach`
  removal suggestion. Named arrays and `Object.entries(x)` keep the assertion.
  Uncounted runner callbacks such as tagged `it.each`
  and `test.extend(...)` still allow removal. This protects
  `expect.assertions(n)` and `expect.hasAssertions()`. The diagnostic remains.
  Matcher replacements that keep the assertion are still available.
- Otherwise, the suggestion drops the `expect(...)` wrapper and keeps only the
  direct query call (`expect(screen.getByText("Save")).toBeDefined();` becomes
  `screen.getByText("Save");`).
- Without `jest-dom`, variable-bound queries (`const btn = screen.getByRole("button"); expect(btn).toBeDefined();`)
  are reported **without a suggestion**, because dropping `expect(...)` around a
  variable would leave a no-op expression statement. If your suite registers
  `jest-dom` through a composed Vitest/Jest config (or across a nested
  `package.json` boundary where config auto-detection stops), set
  `"jestDomSetup": true` so ESLint suggests changing direct and
  variable-bound assertions to `.toBeInTheDocument()`.
- `getAllBy*` and `findAllBy*` never rewrite to `.toBeInTheDocument()` because
  that matcher accepts a single element; they can drop the `expect(...)`
  wrapper for direct calls when the count guard permits it.
- `findBy*` and `findAllBy*` suggestions always preserve or insert `await` so a
  suggestion never leaves a floating promise. When the enclosing function is not
  `async`, the finding is reported without a suggestion.

### Local query and expect helpers

Presence assertions using a relative import for a Testing Library query, a
query container such as `screen` or the result of `setup()`, or an `expect`
wrapper can report the `unanalyzable` advisory. This includes named and
default relative imports used as the wrapper for a known throwing query,
as well as an `expect` returned by `makeExpect()` or a framework `.extend()`
call. Direct relative queries use the standard Testing Library method names.
A definite type diagnostic takes precedence over the advisory. Use direct
Testing Library and framework imports to enable static verification and
suggestions.

## Options

The rule is disabled by default in both presets.

- `expectSources` is an opt-in list of module specifiers, matched exactly as
  written in the import (`"../helpers/test.mts"`), whose named `expect` export
  is trusted like the framework `expect`. Assertions through it get definite
  findings instead of `unanalyzable`. Import aliases (`import { expect as
  check }`) work, a local binding that shadows the import does not count, and
  any helper not listed stays untrusted. The rule never opens the helper file.
  Example: `["error", { "expectSources": ["../helpers/test.mts"] }]`.
- Enabling the rule already reports `expect(result.id).toBe(result.id)` under
  `same-value` for a Vitest import. No `expectSources` entry is needed.
- `same-value` also reports `expect(row[key]).toBe(row[key])` when `key` is a
  `const` bound to a value (not `let`, a bare `declare`, or reassigned), and
  identical comparisons such as `expect(count > 0).toBe(count > 0)`. Calls,
  updates, arithmetic, and differing operands are not reported. It assumes the
  operands are plain data: a getter, proxy or coercion hook that returns a
  different value on each read makes the report wrong, and a single-file rule
  cannot see it. Suppress that line with `no-mistakes-disable-next-line`.
- `jestDomSetup` explicitly declares whether the test runner registered
  jest-dom matchers. Set it to `true` for files covered by a composed config
  that supplies the setup indirectly. Set it to `false` to use the
  query-only suggestion where that registration is unavailable. When omitted, the
  rule checks for direct imports and setup files.

- `severities` maps any subset of the diagnostic codes (`defined-by-type`,
  `same-value`, `truthy-by-type`, `non-negative-bound`,
  `render-container-in-document`, `null-returning-query`, `throwing-query`,
  `unanalyzable`, `discarded-locator`, `defined-then-deref`) to `"error"`,
  `"advisory"`, or `"off"`. Defaults are `"error"` for `defined-by-type`,
  `same-value`, `truthy-by-type`, `non-negative-bound`,
  `render-container-in-document`, and `null-returning-query`, and `"advisory"`
  for `throwing-query`, `unanalyzable`, `discarded-locator`, and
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
  `non-negative-bound`, `render-container-in-document`,
  `null-returning-query`, `throwing-query`, `defined-then-deref`, and
  `unanalyzable`).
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
  `jest-dom`-aware suggestion.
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
