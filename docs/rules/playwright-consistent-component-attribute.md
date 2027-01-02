# `playwright-consistent-component-attribute`

## Why and when

Checks non-canonical test-ID attributes carried by JSX component prop spreads.
A consistent attribute lets Playwright locators and static analysis find the
same DOM hooks.

## What it catches

The check follows a test-ID key from the caller's spread through the
component's props. The finding points to the component opening tag and
names the intrinsic element that receives the attribute. When an explicit
attribute travels through another component's spread, the finding identifies
the explicit attribute at its source.

The receiving component can rule out a key even when the caller spreads
unknown props. For example, `function Stamp({ ink }) { return <i title={ink} />; }`
only reads `ink`. Extra keys in `<Stamp {...settings} />` cannot reach the
element through that parameter. Collecting `...rest` and spreading it on the
element leaves the test ID uncertain.

A nested spread such as `<i {...props.info} />` can forward a test ID from
inside `info`. If the caller passes an unknown spread, the check advises
because it cannot establish which keys reach the element. Reading
`title={props.title}` alone cannot forward those keys.

A direct call such as `<Button {...styles({ "data-testid": "save" })} />`
can carry the same key. The rule follows a local function declaration that
returns a single object literal, including a parameter spread supplied by
an object literal or its default. It also recognizes fixed keys in a local
constant arrow or after constant declarations. A parameter used as a
property value cannot change the key. A runtime spread can.

For a conditional spread, both branches must agree about the test ID.
For example, `flag && { title }` cannot add a legacy key, while
`flag && { "data-testid": id }` remains uncertain.

A local constant can be tested before it is spread. For example,
`const attrs = show ? { title: "Draft" } : null` cannot add a test ID
in `attrs ? <Badge {...attrs} /> : null`. A null or boolean branch contributes
no keys. A branch with a legacy key still disagrees with an empty branch.
Passing the object to a writer also leaves its keys unproven.

The rule can also follow a helper result stored in a local constant.
Reading a property such as `labels.title` does not change the keys spread
from `labels`. Passing the whole object to another function can.

For local components, the rule checks whether every known caller omits
the key. If a caller supplies the key and the component spreads it through
another component to the DOM, the finding points to that caller.
Destructuring the key out of rest props removes it. A rest parameter type
can also explicitly forbid a key with `"data-testid"?: never`. Leaving it
out of a structural type alone still allows extra properties.

When a wrapper spreads its props into an unresolved component, the check
can still rule out the key at the source. For example, if every use of an
exported wrapper is like `<Tile title="Draft" />`, its rest props cannot
supply `data-testid`. A single caller with `<Tile {...unknown} />`, a value
passed to another function or a missing implementation leaves the key
unproven. An export with no known uses provides no evidence. Literal dynamic
imports keep that caller proof open, while computed dynamic imports such as
`import(name)` have no graph edge to the wrapper and do not.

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

For `<Button {...labels()} />`, the rule also follows imported functions
and constant arrows through re-exports, path aliases and workspace packages.
A return of `{ title }` rules out a legacy key. A return of
`{ "data-testid": id }` supplies one. Both arms of a conditional return or
spread must agree. Computed keys, parameter spreads in imported helpers,
reassigned functions and unresolved imports leave the result uncertain.

## Related rules

The ESLint companion checks explicit attribute names and inline spreads
within the current file.
[`playwright-consistent-attribute`](../eslint-rules/playwright-consistent-attribute.md)

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/playwright-consistent-component-attribute.md).
