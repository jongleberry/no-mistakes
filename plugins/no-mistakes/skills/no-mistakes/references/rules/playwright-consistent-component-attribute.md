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

For `<Button {...labels()} />`, the rule also follows imported functions
and constant arrows through re-exports, path aliases and workspace packages.
A return of `{ title }` rules out a legacy key. A return of
`{ "data-testid": id }` supplies one. Both arms of a conditional return or
spread must agree. Computed keys, parameter spreads in imported helpers,
reassigned functions and unresolved imports leave the result uncertain.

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

## Fix

Rename the legacy key where the props are built. To pass the canonical
attribute explicitly, remove the legacy key from the spread object first.
If the spread keys are unknown, list the props explicitly. If the component
cannot be resolved, import its implementation directly. If forwarding is
unclear, destructure the fields the component needs and pass the canonical
key directly to the DOM element.

The rule follows object patterns in parameters, including a rest binding
such as `function Button({ title, ...rest })`. In a local declaration it
only follows patterns without rest. It also recognizes simple property
reads such as `title={bag.title}`.
Reading the legacy key under a different name still counts as reading it.
Computed keys, whole-object aliases, method calls on the props object,
`arguments` and direct `eval` can prevent this proof.

The advisory names the component and the spread value. Replace that
spread with named props or destructure the legacy key out. A local
`const` with fixed keys can be tested in a conditional before spreading
it. Keep both branches free of the legacy key and avoid passing the
object to another function.

## Options, limits and defaults

The rule is opt-in. Common scope and path options select JSX and TSX use
sites. `canonicalAttribute` defaults to `data-pw`. `selectorAttributes`
defaults to `data-testid` and `data-pw`.

The check follows same-name props through direct JSX returns, including
object rest parameters and chains of imported function components. It can
read inline objects, local constants and fixed keys returned by local
or imported helpers. Keep the object local and use direct property reads.
Mutations, escaping aliases, optional calls and results from outside the
project can leave the spread unproven.

Caller evidence for local components requires at least one caller and a
local binding used only as a JSX tag or a direct call with a literal first
argument or literal default. For an exported wrapper spreading its props
into an unresolved component, the rule can also rule out the key when every
same-file and statically imported JSX caller omits it without spreads,
re-exports, namespace or literal dynamic imports, globs, or value escapes, and at
least one caller is visible. Computed dynamic imports such as `import(name)`
have no graph edge to the wrapper and do not keep that proof open. Unused
exports, callbacks and unknown inputs keep that proof open.
Later attributes or spreads can overwrite a forwarded key.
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
