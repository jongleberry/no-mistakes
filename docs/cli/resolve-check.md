# `no-mistakes resolve-check`

Unresolved imports can make downstream impact reports incomplete. The result
identifies imports whose targets could not be resolved.

A dangling link in a project or its `typeRoots` supplies no declarations.
It leaves a missing installed subpath unresolved. Other walk failures still
warn because an unread declaration could supply the module. A package with
`"exports": null` can still supply declarations through its legacy entries.

A React Native or Expo app can import `./Button` while keeping separate
implementations for each platform. For local source files and directory
indexes, TypeScript's `moduleSuffixes` determines which sibling the selected
configuration sees. An import can resolve to a different file under another
configuration. A result describes the selected configuration. Vitest and Jest
can load the plain file independently of that setting, so test plans also
consider the target found without the suffix list.

Workspace entries and subpaths use the importing project's suffix order.
For example, a package exporting `./index.js` can resolve to `index.ios.ts`
while a runner loads `index.ts`. An explicit `./index.ts` manifest target
stays literal under TypeScript 6. A runtime lookup such as
`require.resolve("./Button.js")` keeps `Button.js` even beside `Button.ios.js`.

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

A Node launch such as `spawnSync('node', [join(import.meta.dirname, 'cli.mts')])`
can also explain a dependency. Its `url` row shows whether the script beside
the module was found. A missing script may be built later, so it does not
fail the check.

TypeScript `import lamp = require("./lamp")` declarations can hide broken
paths. The report includes these references and their type-only forms. A
local alias such as `import light = lamp.light` names no additional file.
When TypeScript erases an import-equals declaration, a declaration file
suffices. Conditional exports then use `require` and `types` in manifest order.
An exported alias such as `export import Color = lamp.Color` can name a
type or a value. If only a declaration file is available and the export is
the only possible runtime use, the report marks the import `unknown` because
its output depends on what the symbol denotes.

It follows TypeScript, so that a reported import is one to fix. A path alias that
matches every name does not make packages and builtins missing, and an import that
TypeScript removes from the output needs no runtime file.

An import of `widget/internal` fails when the nearest installed package hides
that subpath with `exports`, maps it to missing target files (including wildcard
entries), or lacks both `exports` and matching files on disk in `bundler`,
`node16` or `nodenext` mode. Erased and type-only imports also check matching
`@types` packages before failing. Before reporting a subpath missing, the check
looks for an ambient `declare module` declaration matching the exact name or a
single-`*` pattern (such as `declare module 'next/root-params'` or
`declare module '*.gql'`) in script `.ts`/`.tsx`/`.mts`/`.cts` and declaration
files (`.d.ts`/`.d.mts`/`.d.cts`) included by the importing file's
`tsconfig.json` (generated files such as `.next/types` included, with `files`
bypassing `exclude` and `include` respecting `exclude`), files reached through
`/// <reference path>` and `/// <reference types>`, `compilerOptions.types` (resolved from the child project's tsconfig folder
even when inherited through `extends`, while `typeRoots` stays relative to the
config that declares it) and automatic `@types` / `typeRoots` packages
(following symlinks, including pnpm layouts and `/// <reference types>`
resolved from a file's real path and `node_modules/@types`), and owning
referenced projects when the nearest config has `files: []` with `references`.
Ambient declarations that only appear in un-included files reached via ordinary
`import` edges are not walked, and declarations inside modules (including
`.mts`/`.cts` and `moduleDetection: "force"` non-declaration files) only
augment existing modules. Matching imports stay `external`. When the tsconfig,
an extended base, a directory, a package manifest (including nested subpath
manifests), a declaration/script file, or a `typesVersions`-only type package
without a fallback entry cannot be read or parsed, the import stays `external`
and the report records the failing path in a structured `warnings` entry
(`{ type: "ambient-declaration-incomplete", file, message }`) in both CLI and
Node output. Ordinary runs do not read those files. Without `exports` (or with
`"exports": null`), disk lookup honors the project's `moduleSuffixes` (also on
`exports` targets) and probes `.json` (for `require` and `bundler` mode) and
`.node` (for `require`, with plain fallback on `require`). A file on disk
cannot override a package's `exports` boundary. Node and Bun builtins stay
`external`, and packages with `typesVersions` (without `exports`) or unreadable
manifests stay `external`. Legacy `node` mode keeps treating the bare import as
external when no alias matches.

When a missing TypeScript base config could decide the resolution mode, the
check leaves the mode unknown. For example, it cannot assume that an import
of `./shimmer.css` resolves to `shimmer.css.js` through bundler suffix lookup.
A child config that explicitly selects bundler resolution still enables it.

A generated file that Git ignores is not a missing import, so it does not fail the
check. On a fresh checkout before code generation runs, a missing Git-ignored target whose
loadable candidate path matches a declared `generatedSources[].outputs` pattern is
also reported as `ignored` with its ignore rule, while broad rules outside
declared outputs still catch typos. It is reported apart, with the ignore rule,
because a broad rule can also hide a real mistake.

A single `resolved` path cannot separate what the TypeScript compiler reads from
what executes at runtime. Each import row keeps `resolved` and adds
`compilerTarget` (the compiler's file, `null` when checked with no physical file
such as a raw asset import, or omitted when compiler resolution does not apply)
and `runtimeTarget` (the local file loaded or referenced by path at runtime).
A plain `require()` in TypeScript and calls through a `createRequire` loader
are runtime references only. TypeScript also resolves `import x = require(...)`
and ordinary `require()` calls in JavaScript.
A resolved `require("./addon.node")` reports the native file as its
`runtimeTarget` in both JavaScript and TypeScript. JavaScript reports
`compilerTarget: null` and TypeScript omits that field.

The owning tsconfig supplies emit options unless a config is forced.
A checked but unresolved import with no compiler file has `compilerTarget: null`.
An `unresolved` or `unknown` row can still name a declaration TypeScript selected.
A `require.resolve()` call or a URL can identify a path without loading the file.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/resolve-check.md)
