# `no-mistakes fetches`

Map Next.js App Router routes to statically analyzable fetch API calls.

A used binding in `const { load: read } = await import("./data")` follows the
fixed module just like a used named import. A shadowed use does not count.

```sh
no-mistakes fetches --root web --format json
no-mistakes fetches /users web/app/users/page.tsx --format md
```

Use this to understand page-to-API coupling and route ownership without running
Next.js. Unproven fetch URLs are still reported. For `fetch(PATH)`, a local or
imported `const` initialized with a string, a template without substitutions,
or a sum of string literals gives the URL in `path` and keeps `PATH` in
`rawPath`. Renamed imports, named re-exports and a barrel consisting solely
of one `export *` are supported. Reading the value through a barrel does
not add calls from the re-exported module. An unresolved argument other
than a static `new Request(...)` (inline or unescaped local `const`) uses
`path` `"dynamic"`. A template uses its text and is marked dynamic when it
contains expressions. Those calls also appear in `unsupported` with `reason`
`"dynamic-path"` and `rawPath`. Absent options or options that provably omit
`method` report `GET`; a static literal or local `const` reports that method in
upper case; unreadable options, spreads that may set `method`, non-closed
method expressions, or an input visibly typed or created as a `Request` that
cannot be followed statically (such as a `let`/`var` `Request`, `.clone()`, or
a `Request`-typed parameter) report `unknown` unless options set `method`.
URL strings and `URL` objects stay `GET`.

A page's fetches include those of the modules it imports and renders or calls. A
module is followed whole: importing one helper lists every call the module can
reach through `import` statements. Rendering `<Card />` with
`const Card = lazy(() => import("./Card"))` also follows the fixed module.
This includes `React.lazy` and named exports selected by
`.then(m => ({ default: m.Card }))`. An imported JSX tag follows the named
or default lazy export, including renamed imports, re-exports and direct
namespace members such as `<Components.Chart />`. The
loader's path resolves from its declaration file, and a `"use client"`
boundary there applies to the component. An unused lazy binding or a computed
import does not add the module. A route lists each call site once for each
side it runs on, however many imported modules lead to it. A `"use client"` or
`"use server"` file runs on one side, so a page and a client component that
both import it list that call once. A file with no directive runs on the side
that imports it. When both a page and a client component import that file, the
call is listed twice, once for each side.
Two calls written in one file are both listed. The order in which routes are
analyzed does not change the list. A barrel (`export ... from`) can expose a
lazy component as described above. For an ordinary component, the traversal
stops at the barrel, so an empty result does not show that the page makes no call.
Imports resolve as they do for `dependencies` and `dependents`: relative paths,
`.js` names for TypeScript sources, tsconfig `paths` and `baseUrl`, and
workspace package names, each with the tsconfig of the importing file. A dotted
name is part of the file name: `./Button.client` is `Button.client.tsx`, never
`Button.tsx`. An npm package, an alias with no target and `import type` are not
followed.

`.js`, `.mjs` and `.cjs` files may contain JSX. A page, or a module it reaches,
can fail to be read or parsed. The report then lists it in `incompleteFiles`
(`file`, `reason`, `message`) and the CLI adds a warning on stderr, because the
calls behind that file are missing. The exit code stays 0. Fix the file before
you conclude that a page makes no call. The field is left out when every file
was read. When no requested target is found, the error also names these files.

Key options: `--root`, `--config`, `--format` (default `human`), `--json`, and
optional route or file targets.

Reports routes for every configured `type: nextjs` project (or a single
inferred app when none is configured), not just one — each app's rewrites
only expand routes for that app's own route tree. An app whose resolved route
root directory does not exist on disk fails the whole run; an ambiguous
`type: nextjs` project whose root cannot be inferred also fails (see
[Multiple frontend apps](../configuration/tests.md#multiple-frontend-apps)).

Configured HTTP client members can contribute static calls; see [HTTP client helpers](../configuration/tests.md#http-client-helpers).

Node API: `fetches(options)`.
