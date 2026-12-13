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

## Related rules

- [`playwright-no-voided-locator`](playwright-no-voided-locator.md) reports discarded Playwright locators through file-local bindings without type information.
- [`test-no-nullish-tolerant-assertion`](test-no-nullish-tolerant-assertion.md) flags nullish-tolerant fallbacks (`nullish-membership`, `nullish-disjunction`), `constructed-instanceof`, `resolves-not-to-throw`, and `same-call`.
- [`test-no-error-message-matching`](test-no-error-message-matching.md) asserts structured error contracts instead of message text.
- [`test-no-skips`](test-no-skips.md) prevents silent test skips from hiding failures.
- [`test-no-wall-time-assertions`](test-no-wall-time-assertions.md) replaces nondeterministic wall-time assertions.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/test-no-unfailable-assertion.md)
