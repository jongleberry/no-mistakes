# `no-mistakes resolve-check`

Check whether every import in one or more files resolves.

```sh
no-mistakes resolve-check src/new-feature.test.ts --format json
no-mistakes resolve-check src/new-feature.test.ts src/changed-module.ts --format json
```

Use this right after writing or moving a file to confirm its imports point at real
modules. It is fully local — it parses only the target file and resolves each
specifier — so it is typically fast (well within the sub-5-second target).
For multiple files it discovers the visible project once, collects the union of
requested import facts once, and classifies files in parallel.

A single file preserves the existing result object. Multiple files return
`{ allResolve, unresolvedFiles, results }`; `results` and `unresolvedFiles` are
sorted and duplicate input paths are checked once. `--format paths` prints the
sorted, deduplicated union of resolved local targets. Human and Markdown output
use a separate block for each file. Any unresolved import exits 1; an invalid
input or operational error exits 2 without a partial report.

Each import is classified `resolved` (points at a local file), `external` (a bare
third-party npm package, Node builtin, or unknown package import), or
`unresolved` (a relative or recognized workspace import whose target is missing,
an aliased import whose target is missing and that nothing else provides, or a
computed `import()` / `require()` / `require.resolve()` specifier). Computed
specifiers such as
`import(\`./${name}\`)` and `import(moduleName)` are included in `imports` with
`computed: true` and `status: "unresolved"` rather than omitted. Identifier
specifiers are still `unresolved`, not `external`. Literal
`next/dynamic(() => import('./x'))` stays `resolved` when `./x` exists.
Expression-free templates such as ``require(`./x`)`` are treated as literals,
matching `import()`. Package string literals such as `import('express')` stay
`external`. The command exits non-zero when any import is unresolved, and lists
the offending specifiers under `unresolved`. Graph edges remain literal-only:
computed imports do not become module neighbors.

Bare imports naming a workspace package use the same visible workspace resolver
as dependency graph `workspace` edges. Static, type, and literal dynamic imports
resolve package `exports` or `main` to root-relative targets; recognized workspace
packages with missing or blocked subpaths are `unresolved`. Installed third-party
packages and unmatched package names remain `external`, so consumers can apply
additional policy to unknown first-party scopes. Package `#imports` mappings are
also checked when recognized.

A declaration file (`.d.ts`) resolves an import that needs no runtime module: an
`import type`, any import in a file that is a declaration file itself, and an
import without `type` whose names the TypeScript file uses only as types, because
TypeScript removes it from the output. It does not resolve an import whose name is
used as a value, an import for its effects (`import "./shapes"`), or a re-export
without `type`: write `export type { Shape } from "./shapes"`. The same holds for an
imported type that a separate `export { Shape }` passes on: write
`export type { Shape }`. An imported name counts as a value when the file reads the
same name as a value anywhere.

A tsconfig path alias with a file comes first, also when a workspace package has the
same name. When no target of the alias exists, the lookup goes on, as in TypeScript.
This matters most for a catch-all mapping (`"*": [...]`), which matches every bare
specifier:

| The import names | Status |
| --- | --- |
| A file of a workspace package | `resolved` |
| A Node.js builtin, such as `path`, `events` or `constants`, or any `node:` or `bun:` name | `external` |
| A package in a `node_modules` above the file, or its `@types` package | `external` |
| A path that the installed package does not have | `unresolved` |
| A package that is not installed, but is a dependency in a `package.json` above the file and inside `--root` | `external` |
| Anything else | `unresolved` |

A path in an installed package exists when a file that `exports` names for it is there, or
the file at the path itself. A wildcard key such as `"./*": "./src/*.ts"` is filled in
first. An `exports` target that cannot be read, such as an array, is not judged, and
neither is a package with `typesVersions` or with a `package.json` that cannot be read:
these paths are `external`. The default `--root` is the current folder, so a
`package.json` above it is not read. A deleted `src/events.ts` behind `"*": ["./src/*"]`
is not reported, because the import loads the builtin `events`.

A module that only `declare module` or a bundler plugin provides is still `unresolved`
under a catch-all mapping. Without a matching alias, installed packages are not looked
up: every bare name outside the workspace is `external`.

In a workspace, the omitted default selects the nearest
tsconfig above the file, with no ownership check; pass `--tsconfig` only to
force a particular config. With only `baseUrl` set (no `paths`), a missing
`baseUrl`-relative import like `src/typo` is indistinguishable from a bare npm
package and is reported `external` rather than `unresolved`. Emitted `.js`/`.mjs`/`.cjs` specifiers resolve to their `.ts`/`.mts`/`.cts`
sources (NodeNext/ESM), and a type-only import resolves declaration (`.d.ts`)
modules. A mixed inline declaration such as `import { type Type, value }`
produces separate static and type rows because those operations can resolve
different conditional workspace `exports` targets. TypeScript
`import x = require()` declarations are not checked.

A literal `new URL("./file", import.meta.url)` has a row with `kind: "url"`. Its
`specifier` is the decoded path without a query or hash. It is `resolved` when the
file, or the TypeScript source of a `.js` path, is in the project. A missing script is
`unresolved` only when its path starts with `./` or `../` and `new URL()` is written
inside the `Worker` or `SharedWorker` constructor call. Any other path, such as
`@/workers/resize.worker.ts` or `package/worker.js`, is looked up beside the module, then
through tsconfig `paths` and `baseUrl`, then as a workspace package. It is `unknown` when
none of them has the file, so write `./gone.worker.ts`, not `gone.worker.ts`, to have a
script beside the module checked. Any other missing target is `unknown`, which does not fail the check:
the code may write that file, or a build may create it. This includes a worker URL that
is stored first, as in `const url = new URL("./gone.worker.ts", import.meta.url)` and
then `new Worker(url)`. To have the script checked, write the URL inside the call.
A worker path without an extension is also `unknown`. A URL that names a directory has
no row, and neither has a URL passed to a recognized file read or glob, such as
`readFileSync(new URL("./data.json", import.meta.url))`: a missing file there does not
change `allResolve`.

If the
file itself has a syntax error, the parser recovers and checks whatever imports
it can still read, so a malformed file may report `allResolve: true` from a
partial list.

Key options: `--root`, `--tsconfig`, `--format`, and `--json`.
Omitted `--format` is human when stdout is a terminal and JSON otherwise.

Node API: `resolveCheck({ file, ... })` returns the single-file result;
`resolveCheck({ files, ... })` always returns the batch result, including for a
one-element `files` array. Provide exactly one of `file` or a nonempty `files`
array.
