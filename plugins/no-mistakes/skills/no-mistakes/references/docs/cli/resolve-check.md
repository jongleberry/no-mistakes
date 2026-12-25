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
`unresolved` (a relative, aliased, or recognized workspace import whose target
is missing, or a computed `import()` / `require()` /
`require.resolve()` specifier). Computed specifiers such as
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
specifier resolves to inside `--root`, Git ignores it, and either it is on disk or
a declaration file beside it (`x.d.mts` for `x.mts` or `x.mjs`) is visible, as in
a fresh checkout. A pattern alone is not enough: with `*.js` ignored, the typo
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
packages with missing or blocked subpaths are `unresolved`. Installed third-party
packages and unmatched package names remain `external`, so consumers can apply
additional policy to unknown first-party scopes. Package `#imports` mappings are
also checked when recognized. Runtime imports cannot be satisfied by declaration
files; type-only imports can. A configured alias takes precedence even when it
matches a workspace package name, including when the alias target is missing.

A configured tsconfig path alias whose target is missing counts as `unresolved`,
not `external`. In a workspace, the omitted default selects the nearest
tsconfig above the file, with no ownership check; pass `--tsconfig` only to
force a particular config. A
catch-all mapping (`"*": [...]`) matches every bare specifier, so under one a bare
npm package whose fallback target is absent is reported `unresolved` rather than
`external`. Conversely, with only `baseUrl` set (no `paths`), a missing
`baseUrl`-relative import like `src/typo` is indistinguishable from a bare npm
package and is reported `external` rather than `unresolved`. Emitted `.js`/`.mjs`/`.cjs` specifiers resolve to their `.ts`/`.mts`/`.cts`
sources (NodeNext/ESM), and a type-only import resolves declaration (`.d.ts`)
modules; when nothing else matches `./x.mts`, `./x.cts`, `./x.ts`, `./x.tsx` or `./x.jsx`, it
reads `x.d.mts`, `x.d.cts` or `x.d.ts`, as TypeScript does. A mixed inline declaration such as `import { type Type, value }`
produces separate static and type rows because those operations can resolve
different conditional workspace `exports` targets. TypeScript
`import x = require()` declarations are not checked.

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
Omitted `--format` is human when stdout is a terminal and JSON otherwise.

Node API: `resolveCheck({ file, ... })` returns the single-file result;
`resolveCheck({ files, ... })` always returns the batch result, including for a
one-element `files` array. Provide exactly one of `file` or a nonempty `files`
array.
