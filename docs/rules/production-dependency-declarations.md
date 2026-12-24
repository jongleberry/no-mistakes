# `production-dependency-declarations`

Reports when a production-reachable file in a workspace package imports a
package that its own `package.json` does not declare under an allowed dependency
field. There are two finding kinds: `dev-only` (the package is declared, but
only under `devDependencies`) and `undeclared` (the package appears in no
dependency field at all). Both matter for the same reason: a filtered
production install (`pnpm deploy --prod`, `pnpm install --prod`) prunes
anything outside `dependencies`/`optionalDependencies`/`peerDependencies`, so
either finding means the import resolves in development only and throws
`ERR_MODULE_NOT_FOUND` at runtime.

"Production-reachable" is computed structurally, not by filename: a file is
reachable if an external package imports it (directly or through a chain of
relative, self-reference or tsconfig alias imports), unless every external
importer matches `testFilePatterns`. Package-internal tooling that nothing outside the package
imports is out of scope. `import type` specifiers are exempt, since
`verbatimModuleSyntax` erases them before runtime. Computed `import()` /
`require()` specifiers (identifiers, interpolations, concatenation) are not
treated as package names; `resolve-check` reports those as unresolved instead.
Specifiers using a non-npm
URL/loader scheme (e.g. Vite's `virtual:app-config`, a `data:` URI) are also
exempt — npm package names can never contain `:`, so these are never a
`package.json` dependency question.

Imports are followed the way TypeScript follows them. `./helper.js`,
`./helper.jsx`, `./helper.mjs` and `./helper.cjs` reach their TypeScript source
when no JavaScript file is there, and tsconfig `paths` and `baseUrl` reach the
file they map to. A specifier that resolves to a file in the importing package
is never a dependency, and the files behind it are checked in turn. A specifier
that resolves to nothing, only to a declaration file, or to a file in another
package still needs a declaration, because the installed package cannot load it.

`workspaceRoots` also bounds which files the scan can see at all, including
for reachability seeding: a package's only external importer living outside
every configured root is invisible to the scan, so that package is never
marked production-reachable and its findings go unseeded. List every root
that participates in the import graph you care about, not just the packages
you want findings for.

The shared `include`/`exclude` filters on a rule application decide which
files are reported, never which files join the scan: reachability seeding and
traversal see every file regardless of the filters, so excluding a package's
importer does not shield the imported package from findings, and excluding an
importing file hides only that file's own findings. With independent entries
in one configuration, each finding is reported when the entry that owns it
includes the file.

Checks prepare import facts before evaluating this rule, retaining recovered
imports and the historical TypeScript/TSX interpretation of source extensions.
Within each rule application, each distinct source/specifier pair is resolved
once, then package reachability uses those prepared relationships. Preparation
and memoization belong to that invocation and do not persist between checks.
With verbose diagnostics enabled, historical import projections also attribute
value-flow extraction and finalization to their source file, including files
with nonstandard extensions. Diagnostics do not widen the rule's source scope.

## Why and when

Use this rule in deployable workspaces before a production-only install or
container build. It catches the dependency declarations that development
tooling often masks.

## What it catches/requires

Every runtime-reachable external package import must be declared in an allowed
runtime field of its owning `package.json`. Type-only imports, test-only roots,
computed `import()`/`require()` specifiers, and non-npm loader schemes are
excluded as described above.

## Valid example

`@acme/app` imports `@acme/lib`, so `packages/lib/index.mts` is
production-reachable. `@acme/tool` is declared in `dependencies`.

```json
// packages/app/package.json
{
  "name": "@acme/app",
  "dependencies": {
    "@acme/lib": "workspace:^"
  }
}

// packages/lib/package.json
{
  "name": "@acme/lib",
  "dependencies": {
    "@acme/tool": "workspace:^"
  }
}
```

```mts
// packages/app/index.mts
import { helper } from "@acme/lib";
export function run() {
  return helper();
}

// packages/lib/index.mts
import { doThing } from "@acme/tool";
export function helper() {
  return doThing();
}
```

## Counterexample

The same graph with `@acme/tool` only in `devDependencies` is a `dev-only`
finding: a production install can prune it.

```json
// packages/app/package.json
{
  "name": "@acme/app",
  "dependencies": {
    "@acme/lib": "workspace:^"
  }
}

// packages/lib/package.json
{
  "name": "@acme/lib",
  "devDependencies": {
    "@acme/tool": "workspace:^"
  }
}
```

```mts
// packages/app/index.mts
import { helper } from "@acme/lib";
export function run() {
  return helper();
}

// packages/lib/index.mts
import { doThing } from "@acme/tool";
export function helper() {
  return doThing();
}
```

## Related rules

[`strict-package-layout`](strict-package-layout.md) checks workspace structure;
[`required-entrypoint-reachability`](required-entrypoint-reachability.md)
checks that selected runtime files are registered.

Required prerequisites are the selected JavaScript/TypeScript sources and workspace
package manifests. Failed reads or parses of these inputs make the rule incomplete.
The legacy import projection also inspects readable text in other extensions, but
those opportunistic candidates are not required source inputs: an unrelated binary
asset, directory, or dangling link cannot make the rule incomplete.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/production-dependency-declarations.md).
