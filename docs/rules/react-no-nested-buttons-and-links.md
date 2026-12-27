# `react-no-nested-buttons-and-links`

Reports native buttons and statically linked anchors nested inside another
button or statically linked anchor in JSX or TSX.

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
`href`. It follows authored children — including an effective `children` prop
when no JSX children are present — through JSX fragments, inline JSX element or
fragment expressions, and the native elements `a`, `button`, `div`, `em`,
`span`, and `strong`.

String literals, untagged template literals, primitive literals, and empty
comment expressions inside a control (such as `<button>{"Save"}</button>` or
``<button>{`Save ${count}`}</button>``) cannot render nested controls and pass
cleanly.

Shapes the rule cannot statically prove safe are routed through the
`unanalyzable` policy (`advise` by default, or `report` / `ignore`) rather than
passed silently:

- An `<a>` with a non-literal `href`, value-less `href`, or trailing attribute
  spread when it sits inside a control or encloses a control or unanalyzable
  child.
- A `<button>`, `<a>`, or allowed inner wrapper (`div`, `em`, `span`, `strong`)
  with no effective JSX children and a spread attribute that could supply or
  overwrite `children` (such as `<button {...props} />` or
  `<button><span {...props} /></button>`).
- A non-literal JSX child expression, `children` prop expression, or spread
  child inside a tracked button or link (such as `<button>{label}</button>` or
  `<button>{t("save")}</button>`), other than a component's own `children`.
- Any component, member tag, or native wrapper element outside `a`, `button`,
  `div`, `em`, `span`, and `strong` (other than `svg` and `math`) inside a
  tracked button or link (such as `<a href="/items"><Icon /></a>`). A native
  `<img>` with no JSX children, `children` attribute or spread passes because
  it cannot contain a nested control.
- A dynamic `import()` or `require()` call with a non-literal specifier (such as
  a variable or a template literal with substitutions), which cannot be followed
  to check shared components. A template literal without substitutions is read
  as its literal specifier, a template whose ending is a known asset or content
  extension (such as `.json`, `.css`, `.mdx`, or `.po`) stays quiet, and a local
  `require` binding is not treated as a module load.
- An `import.meta.glob()` call whose patterns or options cannot be read, or that
  names an alias with no tsconfig `paths` entry, when it may match a script file.

## Shared components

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

A use with text or supported wrappers passes, and a use with a component or an
unknown value is `unanalyzable`. A finding needs proof that every render path
keeps `children` inside a control. When a component may also render them
elsewhere (`cloneElement(children)`, `asChild ? children : <button>…`,
`children || "-"` outside the button, `children` wrapped in an unsupported tag
or component inside a button or link, or `children` passed to a function), or
the link's `href` is not literal, plain text and supported wrappers pass, while
a use that passes a button, link, component, spread, or unknown expression is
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

This check proves ancestry of native `<button>` and `<a>` elements, directly or
through components that render their `children` in one. It does not follow class
components, other props, an element chosen through a variable, wrapper factories other than `memo` and `forwardRef`,
or a component passed as a value.
SVG and MathML subtrees, other interactive native tags, and ARIA or
handler-based controls are outside that scope. Component wrappers, non-literal
child expressions, spreads that may supply `children`, and uncertain `href`
values inside or around controls are surfaced through `unanalyzable` instead of
passed silently.

## Related rules

- [`playwright-require-interactive-test-id`](../eslint-rules/playwright-require-interactive-test-id.md)
  requires test hooks on interactive JSX elements.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/react-no-nested-buttons-and-links.md).
