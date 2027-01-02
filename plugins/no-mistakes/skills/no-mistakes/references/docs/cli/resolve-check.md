# `no-mistakes resolve-check`

Use `--tsconfig` to inspect a platform's `moduleSuffixes` order. The selected
target describes that TypeScript configuration. Use a Jest or Vitest plan to
check whether the plain sibling can also affect tests. For workspace imports,
compare the importing project's `compilerTarget` with `runtimeTarget`.
An explicit TypeScript file in the package manifest stays literal under
TypeScript 6. Use the runtime target for `require.resolve` calls.

Check whether every import in one or more files resolves.

For an erased relative import, the check tries TypeScript's `rootDirs` after
the physical path misses. For example, with `[".", ".react-router/types"]`,
`import type { Route } from "./+types/order"` in `app/order.tsx` can read
`.react-router/types/app/+types/order.ts`. An existing Git-ignored file is
reported as ignored. A runtime import still needs a loadable module.

JavaScript JSDoc `@import` clauses and inline import types appear as `type`
rows. A resolved local type can have a `compilerTarget`. The comment never
loads the module, so its row omits `runtimeTarget`. An unresolved JSDoc type
import sets `allResolve` to `false` and the CLI exits with code 1. A previously
passing JavaScript file can now fail until you correct the import path or
restore the missing declaration.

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

If an npm package in `extends` is missing, restore the package and rerun the
check. When that base could determine module resolution, the check skips
bundler suffix lookup. If the project explicitly uses bundler resolution,
setting `compilerOptions.moduleResolution` to `"bundler"` in the child also
settles the mode.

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

An import of a file that Git ignores, such as a generated module, is `ignored`
rather than `unresolved`. It does not fail the check, is not listed under
`unresolved`, and has no `resolved` value. The row names the file and the rule, so
a real mistake hidden by a broad pattern stays visible:

```json
"ignoredBy": { "path": "src/generated.mts", "source": ".gitignore", "line": 1, "pattern": "generated.mts" }
```

`path` is relative to `--root`. `source`, `line` and `pattern` are what
`git check-ignore --verbose` reports: `source` is relative to the repository root,
or absolute for a global excludes file. Human and Markdown output show the same,
and `--format paths` does not list the file.

A row is `ignored` only when the specifier is a literal, the file is one that the
specifier resolves to inside `--root`, Git ignores it, and either it is on disk,
a declaration file beside it (`x.d.mts` for `x.mts` or `x.mjs`) is visible, or
the loadable candidate path matches a declared `generatedSources[].outputs`
pattern in `.no-mistakes.yml`, as in a fresh checkout before code generation runs. When
an ignored file already exists on disk, it is preferred over missing declared
candidates. A pattern alone is not enough: with `*.js` ignored, the typo
`./typo.js` stays `unresolved`. This covers relative imports, tsconfig aliases,
missing `Worker` scripts, and workspace packages whose entry is named in
`exports`. These stay `unresolved`:

- a workspace package that names its ignored entry only in `main`;
- a file behind a symlinked directory or inside a submodule or nested repository;
- every file outside a Git repository.

Two real mistakes can produce `ignored` rows instead of failing: a build output
left behind after its source was removed or renamed is still on disk (so its
import is `ignored` locally and `unresolved` in a fresh checkout), and a value
import of a module that only has a declaration, such as `shapes.d.ts`, is
`ignored` even in a fresh checkout or CI when an ignore rule covers the missing
`shapes.js`, because it looks the same as a checkout that has not built yet.

For an ignored file that is on disk and should be checked like any other, remove
it from the ignore rules.

Bare imports naming a workspace package use the same visible workspace resolver
as dependency graph `workspace` edges. Static, type, and literal dynamic imports
resolve package `exports` or `main` to root-relative targets; recognized workspace
packages with missing or blocked subpaths are `unresolved`. Accessible installed third-party
packages and unmatched package names remain `external`, so consumers can apply
additional policy to unknown first-party scopes. Package `#imports` mappings are
also checked when recognized, including external redirects guarded by active
`customConditions`.

`compilerOptions.customConditions` from the importing config (or explicit
`--tsconfig`) applies only when the effective resolution mode is `bundler`,
`Node16`, or `NodeNext` (including TypeScript 6 defaults when `moduleResolution`
is omitted). Legacy modes such as `node10`, `classic`, `AMD`, `UMD`, `System`,
and `None` ignore custom conditions. Conditions inherit through `extends`, are
replaced by a child array, and are cleared by `null` or `[]`. A malformed
`customConditions` value counts as unset while the rest of the config still
applies. When multiple
conditions match, `package.json` key order chooses the first branch.

A declaration file (`.d.ts`) resolves an import that needs no runtime module: an
`import type`, any import in a file that is a declaration file itself, and an
ordinary import used only in type positions when `verbatimModuleSyntax` is off.
With that option on, use explicit `import type` to avoid loading the module.
Classic JSX factories and class names in emitted decorator metadata can also
require a runtime file, even without an explicit value read. It does not resolve an import whose name is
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

In `bundler`, `node16` and `nodenext` modes, a subpath hidden by the nearest
installed package’s `exports`, mapped to missing files (including wildcard
entries), or absent on disk in an installed package without `exports` is
`unresolved`, even if an unexported file exists on disk. For erased and
type-only imports, matching `@types` packages are checked before reporting
the subpath `unresolved`. Before reporting a subpath `unresolved`, the check
scans script `.ts`/`.tsx`/`.mts`/`.cts` and declaration files
(`.d.ts`/`.d.mts`/`.d.cts`) included by the importing file’s `tsconfig.json`
(including generated files such as `.next/types`, with `files` bypassing
`exclude` and literal `include` respecting `exclude`), files reached through
`/// <reference path>` and `/// <reference types>`, `compilerOptions.types` (resolved from the child project’s tsconfig folder
even when inherited through `extends`, while `typeRoots` stays relative to the
config that declares it) and automatic `@types` / `typeRoots` packages
(following symlinks, including pnpm layouts and `/// <reference types>`
resolved from a file’s real path and `node_modules/@types`), and owning
referenced projects when the nearest config has `files: []` with `references`
for a matching exact or single-`*` ambient `declare module` declaration (module
augmentations with top-level `import`/`export`, `.mts`/`.cts`, and
`moduleDetection: "force"` non-declaration files do not qualify). Ambient
declarations that live only in un-included files reached via ordinary `import`
edges are not walked. A dangling symlink encountered while walking the
project or its `typeRoots` contributes no declarations and no warning.
If a declaration matches, the import stays `external`. If
the tsconfig, an extended base, a directory, a package manifest (including
nested subpath manifests), a declaration/script file, or a `typesVersions`-only
type package without a fallback entry cannot be read or parsed, the import stays
`external` and the report emits a structured warning in `warnings`
(`{ type: "ambient-declaration-incomplete", file, message }`) naming the failing
path in both CLI and Node output. Ordinary runs do not read those files. For a
mapped subpath the check looks for the target named by `exports` (honoring the
project’s `moduleSuffixes`). Without an export map (or with `"exports": null`)
the file at the path itself can satisfy the check, honoring `moduleSuffixes` and
probing `.json` (for `require` and `bundler` mode) and `.node` (for `require`,
with plain fallback on `require`), walking outer `node_modules` copies if
the nearer one lacks it. A wildcard key such as
`"./*": "./src/*.ts"` is filled in first. An `exports` target that cannot be
read, such as an array, is not judged, and neither is a package with
`typesVersions` (without `exports`) or with a `package.json` that cannot be
read: these paths are `external`. Node and Bun builtins stay `external` even
when a package of the same name is installed. The default `--root` is the
current folder, so a `package.json` above it is not read. A deleted
`src/events.ts` behind `"*": ["./src/*"]` is not reported, because the import
loads the builtin `events`.

A module that is not a subpath of an installed package and that only `declare module` or a bundler plugin provides is still `unresolved` under a catch-all mapping. Without a matching alias, the modern modes still check
installed package subpaths against `exports`. Legacy `node` mode keeps treating bare
names outside the workspace as `external` in this case.

In a workspace, the omitted default selects the nearest
tsconfig above the file, with no ownership check; pass `--tsconfig` only to
force a particular config. With only `baseUrl` set (no `paths`), a missing
`baseUrl`-relative import like `src/typo` is indistinguishable from a bare npm
package and is reported `external` rather than `unresolved`. Emitted `.js`/`.mjs`/`.cjs` specifiers resolve to their `.ts`/`.mts`/`.cts`
sources (NodeNext/ESM), and a type-only import resolves declaration (`.d.ts`)
modules; when nothing else matches `./x.mts`, `./x.cts`, `./x.ts`, `./x.tsx` or `./x.jsx`, it
reads `x.d.mts`, `x.d.cts` or `x.d.ts`, as TypeScript does. A mixed inline declaration such as `import { type Type, value }`
produces separate static and type rows because those operations can resolve
different conditional workspace `exports` targets. TypeScript
`import x = require("./x")` produces a `require` row. The explicit type-only
form produces a `type` row. If only a declaration is available and an exported
alias could be a type or a value, the row is `unknown`. Use TypeScript to
check whether the export needs runtime code.

For `execFileSync('node', [entry])` and `spawnSync('node', [entry])`, look for
`kind: "url"` when the first script argument is a static path relative to the
module. For example, `join(import.meta.dirname, 'cli.mts')` gives `./cli.mts`.
The row shows the same target as the dependency graph, including TypeScript
sources for emitted files. A missing target stays `unknown` and does not fail
the check. Node does not search TypeScript aliases or workspace packages here.

A literal `new URL("./file", import.meta.url)` has a row with `kind: "url"`. Its
`specifier` is the decoded path without a query or hash. It is `resolved` when the
file, or the TypeScript source of a `.js` path, is in the project. A missing script is
`unresolved` only when its path starts with `./` or `../` and `new URL()` itself is the
first argument of the `Worker` or `SharedWorker` constructor call. Any other path, such as
`@/workers/resize.worker.ts` or `package/worker.js`, is looked up beside the module, then
through tsconfig `paths` and `baseUrl`, then as a workspace package. It is `unknown` when
none of them has the file, so write `./gone.worker.ts`, not `gone.worker.ts`, to have a
script beside the module checked. Any other missing target is `unknown`, which does not fail the check:
the code may write that file, or a build may create it. This includes a worker URL that
is stored first, as in `const url = new URL("./gone.worker.ts", import.meta.url)` and
then `new Worker(url)`. To have the script checked, make the `new URL()` call itself the
first constructor argument. A worker path without an extension, or with an extension that
is not TypeScript or JavaScript, is also `unknown`. A URL that names a directory has
no row, and neither has a URL passed to a recognized file read or glob, such as
`readFileSync(new URL("./data.json", import.meta.url))`: a missing file there does not
change `allResolve`.

If the
file itself has a syntax error, the parser recovers and checks whatever imports
it can still read, so a malformed file may report `allResolve: true` from a
partial list.

Key options: `--root`, `--tsconfig`, `--format`, and `--json`.
`--format compact-json` emits compact JSON v1 (`compactVersion: 1`), omitting
default `computed: false` and empty `unresolved` / `unresolvedFiles` arrays.
Omitted `--format` is human when stdout is a terminal and JSON otherwise.

Each row keeps `resolved`, `status`, and `allResolve` as before, and adds:

- `compilerTarget`: root-relative file the TypeScript compiler reads. It is
  `null` when TypeScript module resolution was checked and found no physical
  file (for example a missing relative import, `./example.js?raw`, `./site.css?raw`, `./site.css`, a JSON
  file when `resolveJsonModule` is off, or a `module`-only package). It is
  omitted when compiler resolution does not apply (`url`, `require-resolve`,
  plain TypeScript `require()` calls, `createRequire` loads, computed imports,
  unconfigured workspace packages with no owning tsconfig,
  and external targets). An unresolved or unknown row can still carry a
  declaration file that TypeScript selected. Import-equals and ordinary
  JavaScript `require()` calls can have compiler targets. Emit settings come
  from the owning tsconfig unless a config is forced.
- `runtimeTarget`: root-relative file loaded or referenced by path at runtime,
  when known locally. A `require.resolve()` or URL row can name a path even if
  no code loads it. Erased imports and bundler-only transformations have no
  runtime target.

A resolved `require("./addon.node")` reports the native file as its
`runtimeTarget` in both JavaScript and TypeScript. JavaScript reports
`compilerTarget: null` and TypeScript omits that field.

Node API: `resolveCheck({ file, ... })` returns the single-file result;
`resolveCheck({ files, ... })` always returns the batch result, including for a
one-element `files` array. Provide exactly one of `file` or a nonempty `files`
array.
