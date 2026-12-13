# `no-mistakes/test-no-unfailable-assertion`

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

## Oxlint support

Oxlint runs JS plugins with an empty `sourceCode.parserServices` object even
when `--type-aware` is passed (`--type-aware` powers Oxlint's built-in Rust
rules, not JS plugins). Because no TypeScript `Program` or `TypeChecker` is
exposed to JS plugins:

- **Active under Oxlint:** syntactic and binding-based codes (`same-value`,
  `non-negative-bound`, `render-container-in-document`,
  `null-returning-query`, `throwing-query`, `defined-then-deref`, and
  `unanalyzable`), plus the `throwing-query` autofix under `oxlint --fix` /
  `oxlint --type-aware --fix`.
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
