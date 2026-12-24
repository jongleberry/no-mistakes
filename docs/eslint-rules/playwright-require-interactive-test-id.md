# `no-mistakes/playwright-require-interactive-test-id`

## Why

Interactive controls are high-value test targets. A stable test ID makes their
coverage and automation intent explicit.

## Disallowed

```tsx
<button onClick={save}>Save</button>
```

## Allowed

```tsx
<button data-pw="save-button" onClick={save}>Save</button>
```

A configured interactive component may forward its test ID onto one direct
element through a Radix-style slot:

```tsx
// interactiveComponents: ["Button"]
<Button asChild data-pw="download-original">
  <a href={url} download>Download</a>
</Button>
```

The parent must carry a literal selector attribute. A missing ID, dynamic
value, or spread-only ID is reported on the parent; the single child does not
receive a duplicate finding. Ordinary, non-slot elements keep their existing
selector-presence behavior. Use `playwright-literals` to validate their values.

## Limits

Slot inheritance applies only to components matched by `interactiveComponents`,
using the same import/alias matching as ordinary checks. Native elements and
components outside that list do not establish a slot contract. Only the immediate,
single direct JSX element is covered. Newline indentation and JSX comments are
ignored; text siblings (including same-line spaces), expression children,
fragments, and multiple elements leave the children checked independently.
Nested interactive descendants still need their own IDs.

Later duplicate props or spreads can override earlier props. An unknown spread
after the slot prop prevents proving slot mode. A literal selector must follow
any parent spread to establish that selector. A child spread may override an
inherited ID, so the child remains checked unless it carries its own selector.
Dynamic slot expressions are not evaluated or followed through variables.

A string or expression-free template key, optional chaining, one `const` alias, and `.call` or a literal-array `.apply` are the same static call when this file can see the binding. A nested component that reuses an imported local name is that local component, not the import. `const Alias = Save` is the import only when that `Save` binding is the import, so `function Wrapper(Save) { const Alias = Save; return <Alias />; }` is not `SaveButton`. A computed identifier key is not a static name. `const { Button: Action } = require("./ui")`, `const Action = UI.Button` after `require("./ui")` or `import UI = require("./ui")`, and `import { "Button" as Action }` are that configured component. `as`, `satisfies`, `!`, and instantiation expressions on the alias are transparent, and a `role` value wrapped the same way is still that role.

`<input type="hidden">` needs no test ID, because a user cannot see or operate it. An input
whose `type` is dynamic, or is followed by a spread that may replace it, still needs one.

Another file's re-export is not visible here.

```tsx
// controls.tsx
export { Button as Action } from "./button";
```

```tsx
// form.tsx
import { Action } from "./controls";
// With interactiveComponents: ["Button"], Action cannot be traced to Button here.
export function Form() { return <Action />; }
```

## Related rules

- [`playwright-require-exported-component-attribute`](playwright-require-exported-component-attribute.md)
  covers exported component roots and branches.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-require-interactive-test-id.md)
