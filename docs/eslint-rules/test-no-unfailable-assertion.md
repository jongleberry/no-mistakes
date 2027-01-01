# `no-mistakes/test-no-unfailable-assertion`

## Why

For Bun assertions, a neighboring Vitest or Jest setup file cannot establish that a DOM matcher is available. The query suggestion relies on the current file or an explicit setting.

Repeating the same conditional, logical expression, sum, template, or unary expression on both sides of an equality assertion tests nothing when all operands are primitive literals or constants bound to them. So does awaiting the same plain name on both sides. Calls and object coercion can yield different results on each evaluation.

An assertion that passes for every possible input gives false confidence: it
cannot detect a defect in the code under test. Common shapes include checking
`toBeDefined()` on a value whose TypeScript type excludes `undefined` (such as
`queryByText()` returning `HTMLElement | null`), comparing a value to itself,
checking `toBeTruthy()` on an object or function, wrapping a throwing Testing
Library `getBy*` query in `toBeDefined()` or `.not.toBeNull()`, discarding a
Playwright `Locator` without asserting on it, or guarding a `!.` / `?.`
dereference with an extra `toBeDefined()`.

A throwing query can succeed without incrementing the test's assertion count.
Removing `expect` inside a helper could therefore break a caller that uses
`expect.assertions(1)` or `expect.hasAssertions()`. The rule still reports the
redundant assertion and can suggest replacing the matcher.

ESLint offers both edits as suggestions. Plain `--fix` in ESLint and Oxlint
leaves the assertion intact. Removing it can leave an unused import, violate a
suite-wide assertion requirement or hide a failing check when a query double
returns `undefined`. Switching to `toBeInTheDocument()` can fail for a valid
`within(panel)` query if the panel is detached.

For `forEach`, only a direct array literal such as `[1, 2].forEach(...)` gets
the removal suggestion. Named arrays, `Object.entries(x)` results and custom receivers
still get the diagnostic. The rule cannot verify that their method runs the
callback immediately.

Teams often re-export `expect` from a shared helper. The rule trusts only
helper modules a project lists in `expectSources`, so those assertions get the
same definite findings while arbitrary helpers stay advisory. It also treats
two reads of the same property (such as `result.id`), indexed value or simple
comparison as one value, assuming plain data. A getter, proxy or
coercion hook that returns a different value on each read can make two such
reads differ, and the rule cannot see that from a single file.

When a test checks the error from a deliberately failing assertion, the
failure is the behavior under test. For primitive constants the rule checks
whether the matcher passes, including any `.not`, before reporting.

This rule is opt-in and disabled by default in both presets.

An assertion such as `expect(screen.getByText("ready")).toBeDefined()` is equally
redundant with `expect` from `bun:test`. The query already throws when the element is
absent.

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

## Related rules

- [`playwright-no-voided-locator`](playwright-no-voided-locator.md) reports discarded Playwright locators through file-local bindings without type information.
- [`test-no-nullish-tolerant-assertion`](test-no-nullish-tolerant-assertion.md) flags nullish-tolerant fallbacks (`nullish-membership`, `nullish-disjunction`), `constructed-instanceof`, `resolves-not-to-throw`, and `same-call`.
- [`test-no-error-message-matching`](test-no-error-message-matching.md) asserts structured error contracts instead of message text.
- [`test-no-skips`](test-no-skips.md) prevents silent test skips from hiding failures.
- [`test-no-wall-time-assertions`](test-no-wall-time-assertions.md) replaces nondeterministic wall-time assertions.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/test-no-unfailable-assertion.md)
