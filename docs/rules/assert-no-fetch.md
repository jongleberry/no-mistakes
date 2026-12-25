# `assert-no-fetch`

## Why and when

Use this check when a frontend tree must keep `fetch` out of components so data loading stays in a route or loader. The check stays off until `reactTraits.assertNoFetch` is true or `react check` is passed `--assert-no-fetch`.

## What it catches

A child is followed when it is declared in the same file or imported by a relative path, a tsconfig `paths` or `baseUrl` alias, or a workspace package name. Barrel files (`export ... from`) are not followed: a component imported through one adds no fetch, so a clean result does not show that the tree makes none.

Only exported components that are rendered by their imported name are followed. A file behind any other form, such as a helper that is not exported or a lazy import, is not named, and the check can exit 0.

Components may be in `.tsx`, `.ts`, `.jsx`, `.js`, `.mjs` and `.cjs` files, with JSX in the last three too. A file that cannot be read or parsed gives no finding. Aggregate `check` lists it in `incomplete`, and `react check` names it on stderr and exits with 2 when a component without a violation is declared in that file or renders a component from it.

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
