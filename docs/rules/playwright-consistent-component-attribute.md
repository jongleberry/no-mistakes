# `playwright-consistent-component-attribute`

## Why and when

Checks non-canonical test-ID attributes carried by JSX component prop spreads.
A consistent attribute lets Playwright locators and static analysis find the
same DOM hooks.

## What it catches

The check follows a test-ID key from the caller's spread through the
component's props. The finding points to the component opening tag and
names the intrinsic element that receives the attribute.

## Counterexample

```tsx
// src/button.tsx
export function Button(props: Record<string, unknown>) {
  return <button {...props} />;
}

// src/save.tsx
import { Button } from "./button";
const props = { "data-testid": "save" };
export const Save = () => <Button {...props} />;
```

## Valid example

With the same `src/button.tsx`, use the configured attribute in the caller.

```tsx
// src/save.tsx
import { Button } from "./button";
const props = { "data-pw": "save" };
export const Save = () => <Button {...props} />;
```

A component can consume a prop itself or omit it from the rest object it
spreads. The rule follows the keys forwarded to an intrinsic element.

## Related rules

The ESLint companion checks explicit attribute names and inline spreads
within the current file.
[`playwright-consistent-attribute`](../eslint-rules/playwright-consistent-attribute.md)

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/playwright-consistent-component-attribute.md).
