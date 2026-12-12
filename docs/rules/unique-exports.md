# `unique-exports`

Prevents ambiguous duplicate public export names.

Counterexample: two files in the same checked scope both export `Button`.

Next.js App Router / Pages convention exports (`metadata`, `generateMetadata`,
HTTP method handlers on `route.ts`, Pages data helpers such as `getStaticProps`
and `getInitialProps`, and similar) are exempt only inside a
detected Next.js project. Remix route-module exports (`loader`, `action`,
`clientLoader`, `clientAction`, `meta`, `links`, `ErrorBoundary`) are exempt
only under a configured `type: remix` project's `app/routes/`, `routes/`, or
`app/root.*`, and not when the file stem ends in `.server` or `.client`. A
`@remix-run/*` package.json dependency is not enough.

## Why and when

Use this rule when agents search for an API by name, find one file, and
recreate the same export in another path. A narrow search or single-file
linter may miss the other `getCurrentUser`. Enable it in a shared workspace
so each public name has one definition the agent can reuse or rename.

## What it catches/requires

Two analyzed files must not define the same public export name in the checked
scope, except for documented framework convention exports described above.

## Valid example

```ts
// users.ts
export function getUser() {}
// teams.ts
export function getTeam() {}
```

## Counterexample

```ts
// users.ts
export function getCurrentUser() {}
// teams.ts
export function getCurrentUser() {}
```

## Related rules

[`required-entrypoint-reachability`](required-entrypoint-reachability.md)
checks runtime registration; [`tsconfig-alias-folder-mapping`](tsconfig-alias-folder-mapping.md)
checks import alias targets.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/unique-exports.md).
