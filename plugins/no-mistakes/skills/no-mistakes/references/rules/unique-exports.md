# `unique-exports`

Prevents ambiguous duplicate public export names.

```yaml
projects:
  web:
    root: web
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
detected Next.js project. The App Router also reads `generateStaticParams` in
route handlers, `generateSitemaps` in sitemaps and `generateImageMetadata` in
image convention files. These names still count in ordinary helper modules.
That includes files under any `_`-prefixed folder inside `app/` or `src/app/`,
such as `app/_tools/sitemap.ts`.
The exemption also covers names at the app root or in `src/` that
Next.js reads from `middleware` (`middleware`, `config`), `proxy` (`proxy`, `config`),
`instrumentation` (`register`, `onRequestError`) and `instrumentation-client`
(`onRouterTransitionStart`). Other exports of these files count. An app root is a
folder whose `package.json` declares `next`, or one below it with a `next.config` file.
Remix route-module exports (`loader`, `action`,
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

A JavaScript module and its sibling declaration file count once for each
public name they share (`.js` with `.d.ts`, `.cjs` with `.d.cts`, and `.mjs`
with `.d.mts`). For example, `index.d.ts` can declare `next` whether `index.js`
defines it or re-exports it by name, under an alias, or through `export *`.
The same applies when `index.d.ts` re-exports `next` from `types.d.ts`.
An independent definition of `next` in `other.js` still counts as a duplicate.

A file publishes a name once. Overloads, merged interfaces, and with
`uniqueAcrossTypesAndValues` a type beside a value of the same name, as in
`export const Status = …; export type Status = …`, are not duplicates of each other.
Another file with that name gets one finding. Without that option, types and values
are compared apart, so a file that repeats both gets one finding for each.

A module that imports a name and exports it again publishes the same definition:
`import { db } from "./client"; export { db }` is equal to
`export { db } from "./client"`. This holds for renamed, default, namespace and
type-only imports, and for a CommonJS `const { parse } = require("./parse")` or
`const lib = require("./parse")` whose `parse` or `lib.parse` is exported
unchanged. A binding that is assigned again, wrapped or given a
default is a new definition. So is a member that the file replaces, as in
`lib.parse = wrap(lib.parse); exports.parse = lib.parse`.

An imported type that is exported again counts as a type, also when its package is
not analyzed: `import type { Props } from "ui-kit"; export { Props }` and an
`export interface Props {}` in another file are duplicates, as with
`export type { Props } from "ui-kit"`.

CommonJS names count only when another checked file reads them, because a module
that only a tool loads has names that the tool chose:

- `posts.slugify`, `const { slugify } = require("./posts")`, an import, or a
  re-export reads the name, also when the module is held as `this.posts` or
  `lib.posts`. `posts[name]` reads every name.
- A read through an index file reads the module behind it, also when the index
  passes on whole modules: `module.exports = { ...require("./posts") }`,
  `Object.assign(module.exports, require("./posts"))` or `module.exports = posts`.
- `require` can also come from a helper, as in `const require = makeRequire(import.meta.url)`
  or `import { require } from "./loader"`.
- A specifier that does not resolve, such as an alias that only a bundler or Jest knows
  or a build output, reads the name in the checked files that share its last path
  segments: `@app/posts` can be `src/posts.js` or `src/posts/index.js`. If several files
  share equally many, it reads the name in each. Packages of a `package.json` and Node.js
  built-in modules are not read.
- A module that is only passed on as a whole, such as an ESLint rule in the index
  of its plugin or a migration in a list, is not read by name. Neither is one that
  no checked file requires.
- A choice between modules, such as `production ? a : b` or `commands[name].run()`,
  does not read them by name: they share their names on purpose.
- A key of a `module.exports` object with only literal data as its value, such as
  `{ port: 3000 }`, does not count unless a later write can replace it. A template
  string with a computed part, such as `` `${base}/posts` ``, is not literal data.
  `export default { … }` keys never count.

A duplicate in CommonJS modules that nothing in the checked scope reads by name is
therefore not reported.

## Options and defaults

`uniqueAcrossTypesAndValues` defaults to `false`; set it to `true` when type and
value namespaces must also be unique. Scope comes from the rule application's
projects/tests filters.

## Valid example

```ts
// web/users.ts
export function getUser() {}
// web/teams.ts
export function getTeam() {}
```

## Counterexample

```ts
// web/users.ts
export function getCurrentUser() {}
// web/teams.ts
export function getCurrentUser() {}
```

## Fix

Rename one export, narrow the project scope, or deliberately publish one alias
through an approved barrel rather than defining duplicate names.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

`options.unanalyzable` has no effect on this rule, also not for the CommonJS names
that it leaves out. A CommonJS read is followed only through the forms listed above. A
name that is read in any other way does not count, and nothing is reported for it, so
a clean run does not prove that CommonJS modules have no duplicates. Not followed:

- a local that holds the result of a call, such as `const api = wrap(require("./posts"))`
  and then `api.slugify()`
- a specifier built at run time, such as `require(path.join(dir, name)).up`
- an alias whose last segment is not the name of the file or of its directory, such as
  `@content` for `src/posts.js`; add it to `paths` in `tsconfig.json`
- a loader under another name, such as `const load = createRequire(import.meta.url)`, or
  a `function require` that the file declares itself
- `jest.requireActual("./posts").slugify`

Read the name directly from `require("./posts")`, or use ES modules, to have it compared.

## Suppression

Use `no-mistakes-disable-file unique-exports` for a framework-generated or
intentional alias file, with the public ownership reason in the comment.
A line comment covers one export. Merged interfaces, or with
`uniqueAcrossTypesAndValues` a type beside a value, need one on each, because the
finding otherwise moves to the export without a comment.

Selected source parse failures are prerequisites, not suppressible rule findings.
Aggregate `check` reports the `unique-exports` consumer in `incomplete`, exits
nonzero, and retains findings from independent applications whose inputs parsed.
A file disable directive cannot turn a parse failure into empty symbol facts.
Repair the source syntax or narrow the configured scope explicitly.

## Related rules

[`required-entrypoint-reachability`](required-entrypoint-reachability.md)
checks runtime registration; [`tsconfig-alias-folder-mapping`](tsconfig-alias-folder-mapping.md)
checks import alias targets.
