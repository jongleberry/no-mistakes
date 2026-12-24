# `no-mistakes/playwright-prefer-get-by-test-id`

## Why

`getByTestId` is clearer and less brittle than a CSS selector that manually
spells a configured test-id attribute.

## Disallowed

```ts
page.locator('[data-pw="save-button"]');
```

```ts
let find = page.locator;
find('[data-pw="save-button"]');
```

## Allowed

```ts
page.getByTestId("save-button");
```

```ts
let find = page.locator;
find = page.getByTestId;
find('[data-pw="save-button"]');
```

```ts
page.locator('[data-pw="list"] > li');
page.locator('[data-pw="row"][data-state="open"]');
```

## Limits

Only a selector that is one test-id attribute and nothing else is reported.
`getByTestId` would match other elements for a selector with a combinator, a
second condition, a pseudo-class such as `:visible`, `>>`, or a comma.

A string or expression-free template key, optional chaining, one single-write `const`, `let`, or `var` alias, and `.call` or a literal-array `.apply` are the same static call when this file can see the binding. A computed identifier key is not a static name. `as const`, `as any`, and an instantiation expression on `page.locator` or its selector argument are still that call. A line suppression on one `dragAndDrop` selector does not hide the other selector.

Another file's re-export is not visible here.

```js
// selectors.mjs (page-methods.mjs exports a bound locator helper)
export { locator as find } from "./page-methods.mjs";
```

```js
// e2e/save.spec.js
import { find } from "../selectors.mjs";
// The imported alias is not known to be locator in this file.
find('[data-pw="save"]');
```

## Related rules

- [`playwright-selector-priority`](playwright-selector-priority.md) prefers
  semantic locators before raw selectors.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-prefer-get-by-test-id.md)
