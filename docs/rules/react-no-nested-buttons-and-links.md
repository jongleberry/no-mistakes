# `react-no-nested-buttons-and-links`

Reports native buttons and statically linked anchors nested inside another
button or linked anchor in JSX or TSX.

## Why and when

Enable this check in React HTML source. The HTML content model excludes
interactive descendants from buttons and anchors. Nested controls can make
keyboard activation or focus ambiguous, and invalid tag nesting can contribute
to hydration mismatches. [HTML buttons](https://html.spec.whatwg.org/multipage/form-elements.html#the-button-element),
[HTML anchors](https://html.spec.whatwg.org/multipage/text-level-semantics.html#the-a-element),
[React hydration error](https://react.dev/errors/418).

## What it catches

The rule checks native `<button>` elements and native `<a>` elements whose
effective `href` is a JSX string or string literal expression. A spread before a
literal `href` preserves the literal, and `href={null}` clears a preceding
`href`. The check follows JSX children and effective `children` props
through fragments and standard HTML elements. For example, a paragraph passes
on its own, but a link inside the paragraph still counts.

By default, only a nested button or linked anchor is a finding. Other native elements
such as `input`, `label` and `span` pass on their own, including those with
`role`, `tabIndex` or `contentEditable`. The check still follows their children,
so `<button><label><a href="/">Home</a></label></button>` reports the link.

Set `options.checkInteractiveDescendants: true` to also report other
interactive, focusable, and editable descendants inside buttons and linked
anchors. That opt-in mode covers interactive form and disclosure elements
(`input` other than `type="hidden"`, `select`, `textarea`, `details`,
`summary`, `label`, `embed`, `iframe`, `audio`/`video` with `controls`,
`area` with `href`, and `img`/`object` with `useMap`), interactive ARIA roles
(such as `button`, `link`, and `checkbox`), `tabIndex`, and `contentEditable`.
Dynamic or spread-overwritten values for those attributes follow the
`unanalyzable` policy. Non-interactive values such as `<input type="hidden" />`,
`<audio controls={false} />`, and `<span role="img">` pass.

A spread on an element that writes none of those attributes, such as
`<span {...props}>text</span>`, is not checked, although `props` could supply
one. Reporting every ordinary wrapper would hide the useful advisories.

The check follows simple function components through stable bindings,
imports and explicit re-exports. It looks at the returned markup, including
braced early returns, both sides of an `if`/`else` and forwarded children.
A hook call before a return does not hide that return. A component that returns
a button or linked anchor produces a finding at the use inside the outer control.

```tsx
const Frame = ({ children }) => <time>{children}</time>;
const Mark = () => <svg><circle r="1" /></svg>;
const More = () => <a href="/more">More</a>;
const safe = <button><Frame><Mark /></Frame></button>;
const nested = <button><Frame><More /></Frame></button>;
```

Primitive literals, template strings, stable constants derived from them and
primitive operator results cannot render controls. The check uses explicit
TypeScript scalar types for stable parameters and record fields. Strings,
numbers, `bigint` values, booleans, null, undefined, literals and unions of
these types cannot supply a nested control. The check follows local type aliases,
interfaces and destructured fields with scalar defaults. A field
such as `row.title` can be read more than once when each use of the object
is a field read. Assigning the field or handing the object to another
function prevents that proof. The check still follows the caller's `children`.

A direct call to a stable function declaration can supply a text label when
the check can prove every argument and return value is primitive. This also
works through a static import. A helper that returns its input can pass a
nested control straight through, so `label(props.icon)` keeps an advisory
when `props` is untyped or `icon` has type `any`.

```tsx
type Entry = { title: string | null };
function label(value: string | null) { return value ?? "Open"; }
function Row({ entry }: { entry: Entry }) {
  return <button title={entry.title}>{label(entry.title)}</button>;
}
```

A typed array can establish the item type inside a direct `.map()`
callback. A length comparison before the call preserves the field proof.
The result of a call on an arbitrary receiver still needs its own proof.
The check follows JSX constants read once and inline arrow returns in
`.map()` on array literals and single-use local arrays of primitives.
Conditional children pass when each possible value passes. A proven control
in one branch remains a finding even if a different branch is unknown.

A label such as `rows.map(row => <button>{row.caption}</button>)` can be
checked when a stable array parameter declares the field as text. The field
can come from a directly imported record. A missing declaration or a field whose
type permits JSX leaves the label unproven. A literal list of strings also
proves the callback parameter is text. These proofs apply to the label
inside the callback, independently of what the map call itself returns.

When the check cannot prove a child expression is safe, the advisory names
the expression and suggests a rewrite for that kind of label.

The `unanalyzable` policy (`advise` by default, or `report` / `ignore`) applies
when the check cannot establish what renders. This includes the following cases.

- An anchor with a dynamic or spread-overwritten `href` inside a control or
  around a possible control.
- HTML supplied by `dangerouslySetInnerHTML` on a native element, whether
  written directly or returned by a component. The check cannot tell which
  controls the injected markup contains.
- Spreads that can supply children, unresolved
  components, recursive calls, and children such as `{format(value)}` or
  `{items?.map(render)}` whose result is unknown.
- A dynamic `import()` or `require()` call with a non-literal specifier (such as
  a variable or a template literal with substitutions), which cannot be followed
  to check shared components. A template literal without substitutions is read
  as its literal specifier, a template whose ending is a known asset or content
  extension (such as `.json`, `.css`, `.mdx`, or `.po`) stays quiet, and a local
  `require` binding is not treated as a module load.
- An `import.meta.glob()` call whose patterns or options cannot be read, or that
  names an alias with no tsconfig `paths` entry, when it may match a script file.

## Shared components

A top-level Vitest mock can replace a component with a button or link.
For a literal `vi.mock(import("paper-kit"), () => ({ … }))` factory,
the check follows imports from the test to see what the replacement
receives. A caller such as `<Stamp>Preview</Stamp>` supplies only text.
A caller such as `<Stamp>{render()}</Stamp>` keeps the advisory when the
result is unknown, even if another caller supplies text. A missing module,
a component passed as a value or no visible callers also leaves the
replacement's children unproven. When the check reaches an unknown
child or an unresolved import, the advisory points to that site.

A component that renders its own `children` inside a button or link is not a
finding: the caller decides what goes there. The rule remembers the control and
checks the JSX at each use of the component, in the same file or through imports
and barrel files. `children` means a destructured `children` parameter (including with a default
value, whose expression is also checked inside the control and reported on the
component definition), `props.children`, or `...rest` or `props` spread onto
another such component.

```tsx
// ui/action-button.tsx: no finding
export function ActionButton({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
}

// page.tsx: <a> is nested inside <button>
<ActionButton><a href="/items">Items</a></ActionButton>
```

A use with proven text or transparent wrappers passes. A use with an
unresolved component or unknown value is `unanalyzable`. A finding needs proof that every render path
keeps `children` inside a control. When a component may also render them
elsewhere (`cloneElement(children)`, `asChild ? children : <button>…`,
`children || "-"` outside the button, `children` wrapped in an unsupported tag
or component inside a button or link, or `children` passed to a function), or
the link's `href` is not literal, plain text and supported wrappers pass, while
a use that passes a control, unresolved component, spread or unknown expression is
`unanalyzable`. Testing `children`, as in
`if (!children)`, renders nothing and proves nothing either way.

The component keeps an advisory on its own `{children}` when it is handed on in
a form whose renders are not followed, such as `observer(Button)`,
`dynamic(() => import("./button"))` or `<Slot as={Button} />`, when a use with
content (or a wrapper forwarding `children`, a dynamic/lazy load, `require()`,
an alias such as `memo(Button)`, or a namespace re-export) imports through an
unresolved or ambiguous target (such as a compiled workspace package subpath
export or a bundler-only alias like `@/...`, `~/...`, or `@components`, or any
other undeclared specifier), when a readable `import.meta.glob()` matches it (or
only the export named by its `import` option), when a use with content sits in a
file not selected by the rule (such as a `.js` page or a file outside
`include`), or when a non-literal `import()` / `require()` or unreadable
`import.meta.glob()` sits in a `.ts` or unselected file, so those uses do not
pass unnoticed. For a non-literal template load in an unselected file, relative
prefixes match directly, workspace packages and tsconfig `paths` aliases are
mapped through the canonical graph (including exact entries alongside wildcards,
falling back to the package directory when a workspace package's mapped prefix
matches no visible file, or repository-wide when an alias matches no visible
file), templates ending in a known asset or content extension (such as `.mdx` or `.po`) and
`import.meta.glob()` calls with `?raw`, `?url`, or `as: "raw"` / `as: "url"`
stay quiet, external npm packages and declared dependency prefixes (such as
`@charts/` or `eslint-plugin-`) stay quiet, and undeclared prefixes match by path
segments without falling back repository-wide. An opaque load with no literal
prefix (such as `import(file)`), a prefixed template load, or an unreadable
`import.meta.glob()` keeps the advisory on matching definitions, names the
load's `file:line`, and directs suppression to the definition line. Unresolved
uses are matched across the repository by export
name (and by trailing path segments for unresolved `import()` / `require()`
loads), so an unrelated unresolved default import can keep the advisory on
default-exported buttons or links.

Conditional values are read one branch at a time: `a ? b : c`, `a && b` (only
`b` can render a control), `a || b` and `a ?? b` pass when every branch does.

## Valid example

```tsx
export function ItemActions({ count }: { count: number }) {
  return (
    <div>
      <a href="/items">Items</a>
      <button type="button">{`Save ${count}`}</button>
    </div>
  );
}
```

## Counterexample

```tsx
export function ItemActions() {
  return <a href="/items"><span><button type="button">Save</button></span></a>;
}
```

## Limits

The outer control must be a native button or a statically linked anchor,
possibly inside a component that renders its children there. Class components,
arbitrary props and opaque factories cannot prove a safe return. A type
assertion alone cannot establish what a child renders.

A callback with callers the rule cannot trace keeps an advisory when it
renders their `children` inside a control. Any caller could supply another
button or link. An icon name alone also says nothing about the returned JSX.

Static SVG icons can use sprites (`<use>`), text, gradients and masks.
The check still inspects their JSX children for controls. With
`options.checkInteractiveDescendants: true`, interactive ARIA roles,
`tabIndex`, and `contentEditable` on `<svg>` elements are reported as well.
Unsupported namespaces and dynamic render paths inside controls remain unproven.

## Related rules

- [`playwright-require-interactive-test-id`](../eslint-rules/playwright-require-interactive-test-id.md)
  requires test hooks on interactive JSX elements.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/react-no-nested-buttons-and-links.md).
