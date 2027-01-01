# `playwright-consistent-component-attribute`

## Why and when

Checks non-canonical test-ID attributes carried by JSX component prop spreads.
A consistent attribute lets Playwright locators and static analysis find the
same DOM hooks.

```yaml
rules:
  - rule: playwright-consistent-component-attribute
    scope: repository
    include: ["src/**/*.tsx"]
    options:
      canonicalAttribute: data-pw
      selectorAttributes: [data-testid, data-pw]
```

## What it catches

The check follows a test-ID key from the caller's spread through the
component's props. The finding points to the component opening tag and
names the intrinsic element that receives the attribute.

A direct call such as `<Button {...styles({ "data-testid": "save" })} />`
can carry the same key. The rule follows a local function declaration that
returns a single object literal, including a parameter spread supplied by
an object literal or its default. It also recognizes fixed keys in a local
constant arrow or after constant declarations. A parameter used as a
property value cannot change the key. A runtime spread can.

For a conditional spread, both branches must agree about the test ID.
For example, `flag && { title }` cannot add a legacy key, while
`flag && { "data-testid": id }` remains uncertain.

For `<Button {...labels()} />`, the rule also follows imported functions
and constant arrows through re-exports, path aliases and workspace packages.
A return of `{ title }` rules out a legacy key. A return of
`{ "data-testid": id }` supplies one. Both arms of a conditional return or
spread must agree. Computed keys, parameter spreads in imported helpers,
reassigned functions and unresolved imports leave the result uncertain.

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

## Fix

Rename the legacy key where the props are built. To pass the canonical
attribute explicitly, remove the legacy key from the spread object first.
Give a dynamic spread a static object shape so the rule can trace it.

## Options, limits and defaults

The rule is opt-in. Common scope and path options select JSX and TSX use
sites. `canonicalAttribute` defaults to `data-pw`. `selectorAttributes`
defaults to `data-testid` and `data-pw`.

The check follows same-name props through direct JSX returns, including
object rest parameters and chains of imported function components. It can
read inline object spreads and local constant objects whose references are
spread-only. Later attributes or spreads can overwrite a forwarded key.
Accessor properties, runtime spread sources, opaque component definitions,
spreads within JSX attribute values, unresolved imports, and selected files
with missing analysis facts use `options.unanalyzable`. It defaults to
`advise` and accepts `report` or `ignore`. Repository-level `unanalyzable`
supplies a shared setting.

## Suppression

Use `no-mistakes-disable-line playwright-consistent-component-attribute` on
the opening tag or `no-mistakes-disable-next-line` in a JavaScript comment
on the preceding line. Use `no-mistakes-disable-file` for the calling file.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

The ESLint companion checks explicit attribute names and inline spreads
within the current file.
