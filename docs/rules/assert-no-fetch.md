# `assert-no-fetch`

## Why and when

Use this check when a frontend tree must keep `fetch` out of components so data loading stays in a route or loader. The check stays off until `reactTraits.assertNoFetch` is true or `react check` is passed `--assert-no-fetch`.

## What it catches

A fetch counts when rendering invokes it. That includes a local function
called by the component, an immediately invoked function, an array callback
such as `map`, a `useMemo` calculation and a lazy `useState` initializer.
For example, `[1].map(id => fetch(id))` runs during render. So do a
Promise executor and a method called directly by a class component's
`render()`.
A returned function, a built-in element handler such as `onClick={() => fetch(url)}`,
an effect, a timer and a promise continuation run later. Registering them
does not count. React compares hook dependencies without invoking them.
For example, `useEffect(() => go(), [go])` does not call `go` during render.
A call inside the array, such as `[go()]`, still runs during render.

A built-in element attaches a callback `ref` after rendering. A form's
`action` and a button's or input's `formAction` run on submit. A custom
component can call props with those names during render, so their timing
is unknown. If an unknown API receives a callback that fetches, the
check reports incomplete analysis because the API might invoke it immediately.
This includes a callback in an options object, a render prop or function
children. A custom component can invoke even an `onClick` prop as it renders.

A child is followed when it is declared in the same file, exported or not, or imported by a relative path, a tsconfig `paths` or `baseUrl` alias, or a workspace package name. It is followed when it is rendered as an element or by React's `createElement`, and through `const Body = Loader`, `memo`, `forwardRef`, and `lazy` or `dynamic` around `import("./x")`, also with `.then((m) => m.Name)`.

Some children are not followed, so a clean result does not show that the tree makes no fetch:

- a component imported through a wildcard re-export (`export * from`) or from an npm package
- a component passed as a value: a prop, an object or array entry, a `?:` expression, or a variable inside a component
- a higher-order component of the project, as in `export default withAuth(Page)`
- `export default Body` where `const Body = Loader`, and such a `Body` imported by another file
- another loader for `lazy` or `dynamic`, such as a computed `import()` path
- a helper imported from another file or called indirectly
- elements rendered by a called helper function

The trace follows nested JSX components, class constructors and callbacks
captured by returned functions or object methods. A function returned by
a `useMemo` calculation or lazy `useState` initializer, or stored in
`useRef(...).current`, counts when render calls it or uses it as a JSX
component. Using it only in an effect or built-in click handler keeps it
deferred. Ambiguous return values leave timing incomplete.

A same-file helper can also run inside an eager callback. Array methods such as `map` and `find`
need a known array receiver. An unknown receiver or an `onRenderItem` prop
on a custom component leaves callback timing incomplete.

Named re-exports such as `export { Leaf as Tea } from "./Leaf"` preserve the
child's fetch facts. A direct call to a module-level function in the same
file, including an arrow function, also counts when its body contains a
fetch. Passing the function as a callback does not count as a direct call.
If the helper is reassigned, its original fetch may no longer run. The check
reports incomplete analysis. Use a stable binding to make the call clear.

Components may be in `.tsx`, `.ts`, `.jsx`, `.js`, `.mjs` and `.cjs` files, with JSX in the last three too. A file that cannot be read or parsed gives no finding. Aggregate `check` lists it in `incomplete`, and `react check` names it on stderr and exits with 2 when that file is a target, or when a component without a violation renders a component from it. A file that exports one component with a violation and one that could not be judged exits 2. A broken file behind a child that is not followed is not named, and the check can pass.

A component is a violation when its own fetch facts are non-empty or a child aggregate has a fetch. The finding names the component and, when the extractor recorded one, the first fetch shape:

```text
app/components/Fetcher.tsx#Fetcher: assert-no-fetch GET /api/users at app/components/Fetcher.tsx:4; components here must not fetch while they render, so load the data in a route or loader and pass it as props
```

A `rules` entry for this id does not turn the check on. `react check` and aggregate `check` read `reactTraits.assertNoFetch`, or the CLI and Node `assertNoFetch` flag. The default is off.

## Valid example

A component that renders data it was given and does not call `fetch`.

```tsx
export default function Users({ users }) {
  return (
    <ul>
      {users.map((user) => (
        <li key={user.id}>{user.name}</li>
      ))}
    </ul>
  );
}
```

## Counterexample

```tsx
export default async function Fetcher() {
  const response = await fetch("/api/users");
  return <div>{response.status}</div>;
}
```

A parent that renders this component is also a violation, because the child aggregate still has a fetch.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/assert-no-fetch.md).
