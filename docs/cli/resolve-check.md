# `no-mistakes resolve-check`

Check whether every import in one or more files resolves.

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

Bare imports naming a workspace package use the same visible workspace resolver
as dependency graph `workspace` edges. Static, type, and literal dynamic imports
resolve package `exports` or `main` to root-relative targets; recognized workspace
packages with missing or blocked subpaths are `unresolved`. Installed third-party
packages and unmatched package names remain `external`, so consumers can apply
additional policy to unknown first-party scopes. Package `#imports` mappings are
also checked when recognized. Runtime imports cannot be satisfied by declaration
files; type-only imports can. A configured alias takes precedence even when it
matches a workspace package name, including when the alias target is missing.

Node API: `resolveCheck({ file, ... })` returns the single-file result;
`resolveCheck({ files, ... })` always returns the batch result, including for a
one-element `files` array. Provide exactly one of `file` or a nonempty `files`
array.
