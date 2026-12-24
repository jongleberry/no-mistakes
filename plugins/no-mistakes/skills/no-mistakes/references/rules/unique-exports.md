# `unique-exports`

Prevents ambiguous duplicate public export names.

```yaml
rules:
  - rule: unique-exports
    projects: [web]
    options:
      uniqueAcrossTypesAndValues: true
```

Counterexample: two files in the same checked scope both export `Button`.

Next.js App Router / Pages convention exports (`metadata`, `generateMetadata`,
HTTP method handlers on `route.ts`, Pages data helpers such as `getStaticProps`
and `getInitialProps`, and similar) are exempt only inside a
detected Next.js project. Remix route-module exports (`loader`, `action`,
`clientLoader`, `clientAction`, `meta`, `links`, `ErrorBoundary`) are exempt
only under a configured `type: remix` project's `app/routes/`, `routes/`, or
`app/root.*`, and not when the file stem ends in `.server` or `.client`. A
`@remix-run/*` package.json dependency is not enough.

Fix: rename one export, narrow the rule scope, or use a documented suppression
for intentional public aliases.

## Why and when

Use this rule when agents search for an API by name, find one file, and
recreate the same export in another path. A narrow search or single-file
linter may miss the other `getCurrentUser`. Enable it in a shared workspace
so each public name has one definition the agent can reuse or rename.

## What it catches/requires

Two analyzed files must not define the same public export name in the checked
scope, except for documented framework convention exports described above.

A module that imports a name and exports it again publishes the same definition:
`import { db } from "./client"; export { db }` is equal to
`export { db } from "./client"`. This holds for renamed, default, namespace and
type-only imports, and for a CommonJS `const { parse } = require("./parse")` or
`const lib = require("./parse")` whose `parse` or `lib.parse` is exported
unchanged. A binding that is assigned again, wrapped or given a
default is a new definition.

CommonJS names count only when another checked file reads them, because a module
that only a tool loads has names that the tool chose:

- `posts.slugify`, `const { slugify } = require("./posts")`, an import, or a
  re-export reads the name, also when the module is held as `this.posts` or
  `lib.posts`. `posts[name]` reads every name.
- A read through an index file reads the module behind it, also when the index
  passes on whole modules: `module.exports = { ...require("./posts") }`,
  `Object.assign(module.exports, require("./posts"))` or `module.exports = posts`.
- A module that is only passed on as a whole, such as an ESLint rule in the index
  of its plugin or a migration in a list, is not read by name. Neither is one that
  no checked file requires.
- A choice between modules, such as `production ? a : b` or `commands[name].run()`,
  does not read them by name: they share their names on purpose.
- A key of a `module.exports` object with only literal data as its value, such as
  `{ port: 3000 }`, never counts. `export default { … }` works the same way.

A duplicate in CommonJS modules that nothing in the checked scope reads by name is
therefore not reported.

## Options and defaults

`uniqueAcrossTypesAndValues` defaults to `false`; set it to `true` when type and
value namespaces must also be unique. Scope comes from the rule application's
projects/tests filters.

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

## Fix

Rename one export, narrow the project scope, or deliberately publish one alias
through an approved barrel rather than defining duplicate names.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

Following recall over precision, nothing is silently treated as clean; this rule has no unanalyzable inputs because it compares export names collected from parsed source, so `options.unanalyzable` has no effect on it.

## Suppression

Use `no-mistakes-disable-file unique-exports` for a framework-generated or
intentional alias file, with the public ownership reason in the comment.

Selected source parse failures are prerequisites, not suppressible rule findings.
Aggregate `check` reports the `unique-exports` consumer in `incomplete`, exits
nonzero, and retains findings from independent applications whose inputs parsed.
A file disable directive cannot turn a parse failure into empty symbol facts.
Repair the source syntax or narrow the configured scope explicitly.

## Related rules

[`required-entrypoint-reachability`](required-entrypoint-reachability.md)
checks runtime registration; [`tsconfig-alias-folder-mapping`](tsconfig-alias-folder-mapping.md)
checks import alias targets.
