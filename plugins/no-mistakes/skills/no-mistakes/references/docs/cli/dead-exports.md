# `no-mistakes dead-exports`

A missing or invalid auto-import declaration, a stale source target, or a
framework project whose root cannot be inferred can hide a consumer. The result sets
`partial` and names the declaration in `incompleteFiles` with reason
`auto-import-declaration`. An export can still appear dead until the
declaration is regenerated or `projects.<name>.root` is set.

For Vue files in a project with configured auto-import declarations, the
report counts consumers of the generated default export, including template
tags that resolve to that component. Locally registered tags belong to their
local component. Vue files outside this scope and Svelte files still require
`dependents` for importer queries.

Check whether any files still import the given exports — a fast yes/no before
deleting code.

A C# receiver whose type is visible in source is definite; namespace and
containing-type identity decide the match. A receiver inferred from a factory
or alternative values and a Swift extension's bare property read can point to
more than one declaration. Native call sites return one row per file. A
definite reference takes precedence over a possible match in that file. Only
a possible match on its own carries `possible: true`. If all uses are
possible, the dead-exports report marks the member with `uncertain: true`.

```sh
no-mistakes dead-exports src/utils.mts --format json
no-mistakes dead-exports src/utils.mts oldHelper legacyFn --format json
```

JavaScript JSDoc `@import` and inline `import()` types count even without
`checkJs`. Inspect `incompleteFiles` for `jsdoc-import` before removing a type.
Use `dependents --relationship import-type` to isolate the type consumers.

With no names, every export of the file is checked. A name the file is known
not to export gives ``FILE exports no `NAME` `` and exit 2. Node `deadExports`
rejects the same input. For TypeScript and JavaScript, an explicit importer
still identifies a removed export (`referenced: true`); wildcard importers alone
do not establish that a removed name existed. When a wildcard re-export,
incomplete CommonJS definition, or partial language index (such as Python
module assignments or Rust syntax outside the complete item-level index) leaves
a name unresolved, the result sets `uncertain: true`, does not count toward
`anyDead`, and exits 0.

`importerCount` counts distinct other files, and `referenced` indicates a
nonzero count. A `reason` explains why an export stays out of the dead set
even when the count is zero. When an extension check also applies, the
original `reason` stays in place and `additionalReasons` lists the extension
reason. For example, an Angular server entry can also be a possible WXT
background worker. In that case `uncertain: true` records the possible use
even though Angular already retains the export. Neither case sets `anyDead`
or contributes a name to paths output.

- VS Code loads the value exports `activate` and `deactivate` from the
  extension entry module (`vscode-extension`). An enclosing package must
  declare `engines.vscode` and point `main` or `browser` at the file or its
  TypeScript output. The entry can omit the emitted `.js` suffix even for
  dotted names like `extension.web`. Output can sit beside the source or in
  `outDir`. Without `rootDir`, the common directory of the project's visible
  input sources supplies the root (the config directory for composite builds).
  For example, `client/src/start.ts` can supply `client/out/start.js` through
  `rootDir` and `outDir`. Bundler renames cannot be inferred from those fields.
  An unreadable enclosing manifest leaves unreferenced hooks uncertain.
- In a package declaring WXT, the default export of `background.ts` or
  `background/index.ts` under `entrypoints/` or `src/entrypoints/` can supply
  the background worker (`wxt-background`). The same applies to `.js`.
  WXT can override these directories, so a default with no visible importer
  is uncertain and its importer count stays zero. Named helpers still need
  references. Without a WXT dependency, these paths receive no special handling.
  If the nearest manifest cannot be read, the default stays uncertain.
- Next.js reads App Router exports without application imports. The nearest
  package must declare Next.js. The deepest matching `nextjs` project root in
  that package owns the app and config. The package root is the fallback.
  A root `app` shadows `src/app`. Unused exports in the shadowed tree and
  private folders beginning with `_` can still be reported dead.
  The Next config default at the project root has reason `next-config`.
  Type-only names and unrelated helpers stay eligible for removal.
  A feature counts when the declared Next.js range includes a supporting
  version. An unreadable version such as a workspace reference cannot rule
  out a consumer.
  - Pages (`next-page`) and layouts (`next-layout`) supply a default component,
    `generateStaticParams` and segment settings since Next 13. Next 13.2 adds
    `metadata` and `generateMetadata`. Next 14 adds `viewport` and
    `generateViewport`. Only Next 15 reads `experimental_ppr`. Next 16.3 adds
    `instant` and `prefetch`, and 16.4 adds `ensureStatic`. These page and
    layout options do not protect names in route handlers or helper files.
  - Since Next 13, templates, loading and error boundaries and not-found
    components supply only the default export (`next-component`). Next 13.1
    adds root global errors and 13.3 adds parallel route defaults.
    Next 15.1 adds the `forbidden` and `unauthorized`
    defaults in any segment. Next 15.4 adds the `global-not-found` default
    at the active app root only.
  - Since Next 13.2, route handlers (`next-route`) supply named exports
    `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE`, `OPTIONS`,
    `generateStaticParams` and segment settings. A default function named
    `GET` still needs a consumer.
  - Since Next 13.3, metadata routes (`next-metadata`) supply a default and
    segment settings.
    These include root robots and manifest files, sitemaps (also
    `generateSitemaps` since 13.3.2), icons, apple icons, Open Graph images and Twitter
    images. Images can supply `size`, `contentType` and `generateImageMetadata`.
    Only Open Graph and Twitter images also supply `alt`.
  - Shared segment settings are `dynamic`, `dynamicParams`, `revalidate`,
    `fetchCache`, `runtime`, `preferredRegion` and, since Next 13.4.10,
    `maxDuration`. The check does not infer the rendering mode.
  - At the project root or directly in `src`, Next.js recognizes these
    entry files. The same names inside a route or a nested utility folder
    have no special meaning.
    - `instrumentation` supplies `register` since 13.2 and `onRequestError`
      since 15 (`next-instrumentation`). Client instrumentation in
      `instrumentation-client` supplies `onRouterTransitionStart` since
      15.3 (`next-instrumentation-client`).
    - `middleware` supplies a default or named `middleware` function and
      `config` since 12 (`next-middleware`). Next 16 adds `proxy`, with a
      default or named `proxy` function and `config` (`next-proxy`).
    - `mdx-components` supplies `useMDXComponents` since 13.1.2
      (`next-mdx-components`).
- Playwright and commitlint can consume a config default without an import
  (`playwright-config`, `commitlint-config`). An explicit Playwright test
  configuration or a package script selecting a config supplies that evidence.
  Scripts in any ancestor package up to the analysis root can select a nested
  config. Each script starts in its own package directory.
  A script using default discovery protects the first matching config.
  A shadowed file, an unselected config and a named helper remain removable.
  Declare Playwright paths or globs in `tests.playwright.configs`. Package
  scripts can run `playwright test` or `commitlint` with `--config` (short
  forms `-c` and `-g` respectively). Use literal paths for custom configs.
- React Router framework mode and Remix consume registered route exports
  (`react-router-route`), root exports including `Layout` (`react-router-root`)
  and the server entry default and hooks (`react-router-server-entry`).
  For example, a registered login route can export `loader`, `action`, `meta`
  and a default component with zero importers. Its unused helpers, a client
  entry default and an unregistered module's `loader` can still be dead.
  Installing only `react-router` or `@remix-run/react` leaves ordinary
  single-page apps outside these conventions, even with `app/root.tsx`
  and `app/routes.ts`. Framework tooling or configuration establishes ownership.
  A custom route factory, a mutated route array, a non-literal `appDirectory`,
  unreadable `flatRoutes` options (`ignoredRouteFiles` or `rootDirectory`), or
  unreadable Remix Vite configs (`defineConfig` callbacks, `export default
  config`, `export { config as default }`, mutated plugin arrays, conditional or
  locally wrapped plugin entries, or non-literal plugin options such as
  `routes`, `presets`, or spreads) leave possible framework exports uncertain
  (`react-router-unknown`).
  When a `flatRoutes()` call in `app/routes.ts` has an unreadable
  `ignoredRouteFiles` and a known `rootDirectory`, files that no flat route
  can select are still reported dead: files outside `rootDirectory`,
  dot-prefixed entries, direct files without a route extension, files in a
  route folder other than its selected `route` or `index` module, and files
  nested deeper. An unreadable `ignoredRouteFiles` in the Remix plugin or
  `remix.config` keeps possible framework exports uncertain instead. Known
  registrations in the same list still count.
  For Remix, `app/routes.ts` applies only when `future.v3_routeConfig` is
  enabled. Flat routes recognize only supported route extensions for both
  direct files and directory `route`/`index` entries.
- In a package that declares a TanStack Router or Start package, a value export
  named `Route` initialized by a TanStack route factory (`createFileRoute`,
  `createLazyFileRoute`, `createRootRoute`, `createRootRouteWithContext`, or
  `createServerFileRoute`) inside `routesDirectory` (from `tsr.config.json`, or
  `src/routes` by default) has reason `tanstack-route`. Files under `-`-prefixed
  segments and other named exports stay subject to the check. An unreadable or
  malformed `tsr.config.json` marks the report `partial: true` and keeps a
  matching `Route` export `uncertain: true`. In a package that declares
  `@tanstack/react-start` or `@tanstack/solid-start`, `getRouter` and
  `createRouter` from `src/router.*`, `startInstance` from `src/start.*`, and
  the default value export of `src/server.*` have reason `tanstack-start-entry`.
- In a package declaring `@sveltejs/kit`, `sveltekit-route` covers framework
  consumers under `src`. For example, removing a server `load` can leave a page
  without its data. An unused helper beside it still counts as dead.
  - Under `routes`, `+page`, `+page.server`, `+layout` and `+layout.server`
    consume `load`, `prerender`, `ssr`, `csr`, `trailingSlash` and `config`.
    Both page modules also consume `entries`. Only `+page.server` takes `actions`.
  - `+server` consumes HTTP handlers, `fallback`, `prerender`, `trailingSlash`,
    `config` and `entries`.
  - `hooks.server` and `hooks.client` consume `handleError` and `init`.
    Only `hooks.server` consumes `handle` and `handleFetch`. Universal `hooks`
    consumes `reroute` and `transport`.
  - Kit 2 also reads `handleValidationError` in `hooks.server` and `match` in
    direct `params` modules with alphanumeric or underscore names. Kit 3
    removed both. These exports stay protected when the dependency range
    permits Kit 2 or the version is unknown.
- In a package declaring `astro`, `astro-endpoint` covers HTTP methods, `ALL`
  and `prerender` in `src/pages` endpoints, plus `getStaticPaths` for dynamic
  routes. Astro skips underscore-prefixed segments. The same reason protects
  `onRequest` in `src/middleware` or its directory index when the direct file
  is absent. The `collections` export in `src/content.config` has reason
  `astro-content`. Both frameworks use default source paths and `.js` or
  `.ts` modules. Declaration files do not supply runtime handlers.
- The default of the active Vite config of a configured `type: vitejs`
  project has reason `vite-config`. The default of a Vitest config selected
  by the configured test targets, directly or as a static project config, has
  reason `vitest-config`. With configured Vitest projects and no explicit
  config list, Vitest loads the first root `vitest.config.*` or falls back to
  the first `vite.config.*` in Vitest order. A workspace or projects file
  can supply the project list alongside that root config. Shadowed configs
  and named helpers remain subject to the check. Looking up a default by
  its local name gives the same result as asking for `default`.
  When the project list cannot be resolved, an unused default is uncertain
  only if Vitest accepts the filename as a project config. Explicit paths
  and globs accept names starting with `vite.config.` or `vitest.config.`,
  optionally with one label before `.config.` (for example,
  `vite.unit.config.ts`). The label accepts ASCII letters, digits, underscores
  and hyphens. An unused default in `Button.tsx` still counts as dead.
- Storybook consumers apply only when active Storybook `main` config files are
  explicitly listed under `tests.storybook.configs` in `.no-mistakes.yml` (for
  example `tests.storybook.configs: .storybook/main.ts` or a list of config
  paths). Each configured `main` file retains its default value export—or, for a
  CommonJS `main` config without a `default` export, its CommonJS exported
  properties (`storybook-config`). The active sibling `preview` file in that
  config directory (first existing match in `.js`, `.ts`, `.jsx`, `.tsx`,
  `.mjs`, `.mts`, `.mtsx`, `.cjs`, `.cts`, `.ctsx` order) retains its default
  value export and Storybook project-annotation named value exports
  (`parameters`, `decorators`, `loaders`, `argTypes`, `argTypesEnhancers`,
  `args`, `argsEnhancers`, `globals`, `globalTypes`, `initialGlobals`, `tags`,
  `beforeAll`, `beforeEach`, `afterEach`, `render`, `renderToCanvas`,
  `applyDecorators`, `runStep`, `mount`, `testingLibraryRender`) with reason
  `storybook-preview`, while shadowed previews and unrelated helpers remain
  dead. A non-declaration module with a default value export that matches a
  configured `main` file's static `stories` globs (string globs, directory
  shorthand including directory names containing dots, or `{ directory, files? }`
  entries, with slash-sensitive `*` matching Storybook's picomatch semantics)
  retains its default export, `__namedExportsOrder`, and named value exports
  permitted by static `includeStories` and `excludeStories` arrays or regex
  literals (`storybook-story`); type-only exports, excluded helpers, modules
  without a default export, and unmatched story files remain dead. When a
  configured `main` file is missing, unreadable, unparseable, uses an
  unsupported or multi-argument config wrapper call, overwrites or mutates
  `module.exports`, or has dynamic or unreadable `stories` entries,
  `dead-exports` sets `partial: true` with an entry in `incompleteFiles`
  (`operational-error`, `parse-error`, or `unresolved-glob`) and marks affected
  candidate exports `uncertain: true`. When a matched story file's meta export
  or `includeStories`/`excludeStories` filter cannot be statically evaluated,
  its default export and `__namedExportsOrder` stay retained while undecided
  named value exports are marked `uncertain: true`.
- In Angular CLI (`angular.json`) and Nx (`project.json`) projects, parsed as
  JSONC (allowing comments and trailing commas), targets that use
  `@angular/build:*`, `@angular-devkit/build-angular:*`, or the `@nx/angular:*`
  and `@nrwl/angular:*` executors that accept these options (`application`,
  `browser-esbuild`, `webpack-browser`, `webpack-server`) count importers of the
  matching export from a `fileReplacements` `replace` file on its `with` file
  (`angular-file-replacement`); exports that the `replace` file does not have
  imported remain dead. The default value export of a file named by `server`
  (or `main` on a `:server` or `:webpack-server` builder) has reason
  `angular-server`, while named exports in that file remain dead. The named
  `reqHandler` value export of a file named by `ssr.entry` has reason
  `angular-server`, while its default export and other named exports remain
  dead. A malformed, empty, or unreadable `angular.json`, an unreadable
  `project.json`, or a malformed or empty Angular `project.json` marks the
  report partial and leaves otherwise-dead exports uncertain only for files
  under that manifest's folder.
- Go package-level test, benchmark, example and fuzz functions in a
  `_test.go` file of a configured module have reason `go-test`. A similarly
  named method, type, variable or constant gets no exemption. Functions
  must match the runner signature. The last comment group in an example
  body must specify expected output, even inside a nested block. Later
  statements do not change that group.
- Go methods in a complete local production interface implementation or a
  method set passed to `sort.Sort` in the same package (including its tests)
  or another analyzed package or related test have reason `go-interface`. When
  a local interface signature cannot be checked (including generic interfaces,
  aliases of interface literals, and unnamed or function-local interfaces), or
  when a named or anonymous interface (in parameters, results, struct fields,
  or inside functions) in a related package (a consumer or an import of a
  consumer) or related test requires that method name—for a plain method or one
  promoted through a wrapper, including across platform-specific overrides—a
  method with that name stays uncertain (`uncertain: true`). Methods promoted
  by struct embedding (including partial sort wrappers declared in
  same-package tests), sort method sets on generic types, and unresolved or
  interface-typed `sort.Sort` arguments (from production code, or from tests
  belonging to or transitively importing the queried package; unrelated tests
  do not count) leave plausible matches uncertain (`uncertain: true`). When Go
  declarations in a related file cannot be parsed, the report sets
  `partial: true`, lists the file in `incompleteFiles` with `parse-error`, and
  keeps methods whose names appear in that file's lexical facts uncertain
  (`uncertain: true`, `reason: "go-interface"`). A method named `Less` alone
  is insufficient.
- When `uncertain` is true with zero importers, inspect the declaring file
  for C# or Swift reads (`same-file`), the virtual dispatch contract
  (`csharp-override`, `swift-override`), or Swift encoding and decoding
  (`swift-codable`). Look for conformances in other files of the same target.
  For `swift-protocol` and `csharp-interface`, check inherited requirements,
  conformances added by Swift extensions and C# partial declarations.
  Only Swift protocol declarations supply requirements. A helper added
  solely by a protocol extension does not require a matching member.
  For `same-file`, check Swift type alias targets and their generic arguments.
  For `unresolved-base`, inspect the
  missing base declaration or framework contract before deleting a member.
  Check custom coding keys and implementations before removing a field.
- A bound C# extension call counts its file (`importerCount`) once for the
  method and the declaring static class (`csharp-extension`) only for
  primitive receiver and argument types (`string`, `int`, `bool`, or `char`),
  including extension classes imported with `using static`. A call on an
  integer cannot keep a string extension alive, and numeric receiver
  conversions stay excluded. Non-primitive types, unresolved receivers,
  ordinary argument conversions (such as `char` to `int`), and competing
  viable overloads leave a candidate uncertain without inventing an importer
  count.

For a known export, `referenced` and `importerCount` describe its consumers.
Exit 1 means at least one checked export is dead; exit 0 means no checked
export is dead (including when rows are `uncertain: true`); exit 2 means an
explicit name was ruled out as not exported.

References are counted from import edges, including re-export barrels (named and
`export *`), namespace imports (`import * as ns`), default imports, `import()`,
whole-module `require()` and `import.meta.glob`. A glob counts as a load of
every export of each file its patterns match, eager or lazy, in a single
pattern or an array, with negated patterns excluding their matches; with
`{ import: "name" }` only that export counts. A load counts for the exports it reads (by member,
destructuring, `.then`, or `React.lazy` and `next/dynamic` for `default`), and
for every export when the module is passed on whole. A preload that reads nothing
does not count, and neither does an `import()` that only names a module for
`vi.mock`, `vi.doMock`, `vi.unmock` or `vi.doUnmock`, or a
`typeof import("./x")` that only types a mocked module: on the `mock` or
`doMock` call itself or, inside that mock's factory, on `importOriginal`,
`vi.importActual`, `jest.requireActual`, an `as` type or a type annotation.
Outside a factory, the type on `importActual` or `requireActual` counts for
every export. The calls themselves are not counted, so without that type an
export that a test reads only through them is reported dead. This applies to
importer lists only: `dependents file#symbol` and symbol test plans still follow
a mocked module's `import()` and type, because a partial mock runs the real code.
A load read with a
computed or string key counts for every export. An inline type counts too:
`import("./x").Name` for `Name`, and `typeof import("./x")` for every export.
An `import()` or `require()` whose path is built at run time gives no importer,
so a "dead" verdict means "no file imports this symbol." When such a path may
name the queried file, the report sets `partial: true` and lists the loading
file with the reason `computed-import`. A template that starts with `./` or
`../`, such as `` `./pages/${name}.tsx` ``, may name only files under that fixed
start. A variable (also a constant one), a concatenation or an alias may name any
file. An `import.meta.glob` call that cannot be read (a non-literal argument or
option, an extglob group, or a pattern that starts with `**`) is listed with the
same reason, unless its literal patterns end in another extension or a `**`
pattern does not match the queried file. Only the Vite config may know an alias
that no tsconfig `paths` entry names. A glob pattern under such an alias gives no
importer, but the other patterns of the call still do. When an exclusion or the
`base` uses such an alias, the whole call gives none, because each match is in
doubt. The file is listed with the reason `unresolved-glob`, unless the patterns
in doubt end in another extension: an `@assets/*.svg` glob leaves a `.ts` file
certain. To fix it, add the alias to `paths`.

A runtime namespace import (`import * as ns`) counts every export as
referenced. An `export *` barrel keeps forwarded names referenced even if
unused. A type-only namespace import (`import type * as ns`) counts only
the members read. For example, `type Paint = ns.Color` keeps only `Color`
referenced, while `type Module = typeof ns` counts the whole namespace.

Consumers that import through a recognized **workspace package name** such as
`@scope/pkg` are resolved through the workspace package's visible entry points,
so cross-package imports can keep exports alive. A configured tsconfig `paths`
alias or `baseUrl` resolution takes precedence and can resolve a subpath even
when the package's `exports` blocks it. A missing or blocked subpath creates no
edge when workspace resolution handles it. Third-party packages are outside
this query's project-wide reverse index.

Key options: `--root`, `--tsconfig`, `--format`, and `--json`.
Omitted `--format` is human when stdout is a terminal and JSON otherwise.

Node API: `deadExports(options)`.

The reverse scan adds `partial` and `incompleteFiles` to structured output.
Each incomplete file reports a root-relative `file`, a `reason`
(`operational-error`, `parse-error`, `component-resource-gap`, `missing-facts`, `missing-symbols`,
`computed-created-require`, `computed-import`, `unresolved-glob`,
`jsdoc-import`, `incomplete-cjs-exports`, `unread-include`, or
`auto-import-declaration`), and a `message`. The list covers the prepared TS/JS candidate inventory as well as reached
component scripts (`.vue`, `.svelte`, `.astro`, `.mdx`) and Angular resource
metadata: external `<script src>`, unsupported script `lang`, markup or script
syntax errors, unresolved workspace component imports, and builder-dependent,
non-literal, or missing Angular resource metadata are reported with
`component-resource-gap`. A failed file may contain an import that cannot be
recovered, so its relevance can be unknown.
Recovered imports may still contribute results when a parser diagnostic exists.
`partial: false` means no recorded collection gaps; it does not guarantee that
all runtime references or unsupported syntax were resolved. When `partial` is
true, treat empty lists and zero counts as known results, not proof of absence.
Human output prints the same warnings. `--format paths` retains the path list
without diagnostics; use JSON before making decisions that depend on absence.

`anyDead`, `referenced`, importer counts, and exit status retain their existing
meaning. A partial report with `anyDead: true` is not sufficient evidence to
delete an export; repair the listed files and rerun the query first.

## Language files

For a configured Swift, .NET, Python, Go, Rust, Rails, PHP, Java, Kotlin,
Elixir, or Dart file, `dead-exports` checks declarations from the language
facts. `referenced` is true when another file has a proven reference of that
name. `importerCount` is the number of distinct referencing files. With no
names, every indexed declaration is checked, sorted by name. On a language
file, references are kept only while a declaration exists, so a removed
declaration has no explicit importer evidence.

For a Rust file whose export index is complete — item-level declarations (`fn`,
`struct`, `enum`, `trait`, `type`, `const`, `static`, `mod`),
`pub` inherent `impl` members, `doc` attributes, and strictly private `use`
items, with no non-doc attributes, macros, `pub use`, trait `impl`s, or public
enum variants or trait items — an undeclared or removed name exits 2 with
``FILE exports no `NAME` ``, and Node `deadExports` rejects the same input. For
other configured languages (where the declaration index can be partial, such as
Python module assignments) or a Rust file whose export index is incomplete, an
undeclared or removed name with no known use returns `referenced: false` and
`uncertain: true` (exit 0, not counted in `anyDead`, omitted from
`--format paths`).

For Rust, `dead-exports` indexes item-level declarations and `pub` inherent
`impl` members, not enum variants or trait items (methods, associated types, or
associated constants). Omitting names lists only indexed item-level and inherent
`impl` exports. When a file declares a public `enum` with variants or a public
`trait` with items, the index is treated as incomplete so querying a variant or
trait item returns `uncertain: true` instead of exiting 2 or marking it dead.

PHP counts `use` sites, same-namespace class references and fully qualified
class references. A query for `Greeter` in its declaring file also matches
references to `App.Greeter`. Exit 1 means at least one checked
name is dead. The command does not guess references the extractor did not
record. There is no `--config` flag; the command reads the `.no-mistakes.yml` at
`--root`.

A Rust result also has `uncertain: true` when no use is known, but a package
compiles a file that cannot be told, and a file that it could be, or a module
below that one, contains the name. The same goes for a file of another package
that takes the name from the crate root, when a macro writes the re-export there
or the compiling package is not listed. Outside those unread-code and
incomplete-index cases, `uncertain` is omitted. An uncertain name does not count
in `anyDead`, does not change the exit code, and is not in `--format paths`. A
name with a known use can have more of them in such a file: the report is then
partial too, and `importerCount` can be too low. `incompleteFiles` names the
code with the reason `unread-include`: check by hand which file it compiles or
which declaration it uses, or write the path as a literal and the re-export
outside the macro. See
[Names that repeat](../graph-edges.md#names-that-repeat).

For Python methods, check `incompleteFiles` for `unproven-python-receiver`
before removing a method. Inspect the call at the reported file and line.
A proven receiver in another file counts toward `importerCount`. If only
unproven same-named calls exist, the method is `uncertain` and does not
count toward `anyDead`.
