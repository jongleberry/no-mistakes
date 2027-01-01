# `assert-no-fetch`

Reports a React component whose render path fetches, including a fetch inherited from a rendered child.

Built-in element event handlers, effects, timers and promise continuations are deferred.
The second argument of `useEffect`, `useLayoutEffect`, `useInsertionEffect`,
`useCallback` and `useMemo` compares dependencies. Keep the dependencies
React requires. A callback reference in the array is safe, but a call in
the array still runs. Built-in element refs and submit callbacks
(`form.action`, `button.formAction`, `input.formAction`) run later.
Custom components can invoke props with those names during render.
Array iteration, memo calculations and lazy state initializers run during render.
Promise executors run immediately. A render prop, function child or callback
inside options for an unknown API can run during render. Inspect the incomplete
analysis message for these uses. Make the
invocation explicit or put the request inside the event handler that needs it.

## Why and when

Use this check when a frontend tree must keep `fetch` out of components so data loading stays in a route or loader. The check stays off until `reactTraits.assertNoFetch` is true or `react check` is passed `--assert-no-fetch`.

A child is followed when it is declared in the same file, exported or not, or imported by a relative path, a tsconfig `paths` or `baseUrl` alias, or a workspace package name. It is followed when it is rendered as an element or by React's `createElement`, and through `const Body = Loader`, `memo`, `forwardRef`, and `lazy` or `dynamic` around `import("./x")`, also with `.then((m) => m.Name)` or `.then((m) => ({ default: m.Name }))`.

Not followed, so check these by hand or rewrite them as an imported element:

- a component imported through a wildcard re-export (`export * from`) or from an npm package
- a component passed as a value: a prop, an object or array entry, a `?:` expression, or a variable inside a component
- a higher-order component of the project, as in `export default withAuth(Page)`
- `export default Body` where `const Body = Loader`, and such a `Body` imported by another file
- another loader for `lazy` or `dynamic`, such as a computed `import()` path or `dynamic({ loader })`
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

A finding can come from a child that is not exported. The `fetch` can be in the same file or in an imported one.

Components may be in `.tsx`, `.ts`, `.jsx`, `.js`, `.mjs` and `.cjs` files, with JSX in the last three too. A file that cannot be read or parsed gives no finding. Aggregate `check` lists it in `incomplete`, and `react check` names it on stderr and exits with 2 when that file is a target, or when a component without a violation renders a component from it. A file that exports one component with a violation and one that could not be judged exits 2. A broken file behind a child that is not followed is not named, and the check can pass. Fix the named file, or exclude it from the frontend tree.

## What it catches

A component is a violation when its own fetch facts are non-empty or a child aggregate has a fetch. The finding names the component and, when the extractor recorded one, the first fetch shape:

```text
app/components/Fetcher.tsx#Fetcher: assert-no-fetch GET /api/users at app/components/Fetcher.tsx:4; components here must not fetch while they render, so load the data in a route or loader and pass it as props
```

A `rules` entry for this id does not turn the check on, and needs no target. An entry gives a warning while `reactTraits.assertNoFetch` is off. `react check` and aggregate `check` read `reactTraits.assertNoFetch`, or the CLI and Node `assertNoFetch` flag. The default is off.

## Options and defaults

There are no rule-local options. An unknown key under `options` fails configuration validation. Shared `effort` and `unanalyzable` keys are accepted and do not enable the check.

```yaml
rules:
  - rule: assert-no-fetch
    scope: repository
reactTraits:
  frontendRoot: app
  assertNoFetch: true
```

`assertNoFetch` defaults to false. `frontendRoot` selects the tree the standalone React command analyzes. The `rules` entry above only reserves the id.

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

## Fix

Move the fetch to the route or loader that owns the request, and pass the loaded data in as props. Removing the call from the parent is not enough while a rendered child still fetches.

## Suppression

Use `no-mistakes-disable-next-line assert-no-fetch` on the fetch, or `no-mistakes-disable-file` at the top of a generated component. Prefer moving the fetch.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

`server-route-client-boundary` keeps client helpers out of configured server route folders. This check is the React-tree fetch ban. The command is `react check`.
