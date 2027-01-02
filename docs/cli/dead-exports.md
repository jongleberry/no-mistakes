<!-- cspell:ignore prerender mtsx ctsx -->

# `no-mistakes dead-exports`

A missing or invalid auto-import declaration or a stale source target can hide
a consumer. The result sets `partial` and names the declaration in
`incompleteFiles` with reason `auto-import-declaration`. An export can still
appear dead until the declaration is regenerated.

For Vue files in a project with configured auto-import declarations, the
report counts consumers of the generated default export, including template
tags that resolve to that component. Locally registered tags belong to their
local component. Vue files outside this scope and Svelte files still require
`dependents` for importer queries.

An export with no known consumers may be a removal candidate. The result
describes references visible within the analyzed repository. External consumers
can still exist.

A C# receiver whose type is visible in source is definite; namespace and
containing-type identity decide the match. A receiver inferred from a factory
or alternative values and a Swift extension's bare property read can point to
more than one declaration. Native call sites return one row per file. A
definite reference takes precedence over a possible match in that file. Only
a possible match on its own carries `possible: true`. If all uses are
possible, the dead-exports report marks the member with `uncertain: true`.

A Svelte or Vue component can be the only consumer of an export, even when
nothing imports the component itself. Both Svelte script blocks and Vue's
regular and setup scripts count. A renamed import counts for its original
name. A namespace import can read every export. If a script cannot be
analyzed, the report is partial and otherwise dead names remain uncertain.

A TypeScript export can become a removal candidate when its only apparent
caller used a root alias that does not apply in the caller's nested project.
The command exits 1 when at least one export is dead. A valid nested mapping counts
even when its target is outside the project's `baseUrl`.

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
    removed both and reads the `params` export of `src/params` or
    `src/params/index` instead. Each export stays protected when the
    dependency range permits its major or the version is unknown.
- In a package declaring `astro`, `astro-endpoint` covers HTTP methods, `ALL`
  and `prerender` in `src/pages` endpoints, plus `getStaticPaths` for dynamic
  routes. Astro skips underscore-prefixed segments. The same reason protects
  `onRequest` in the one middleware file Vite resolves: `src/middleware` with
  `.mjs`, `.js`, `.mts` or `.ts`, in that order, then its directory index. The
  `collections` export in `src/content.config` has reason `astro-content`.
  Both frameworks use default source paths and `.js` or `.ts` modules.
  Declaration files do not supply runtime handlers.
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
  explicitly configured in `tests.storybook.configs`. Each configured `main`
  config retains its default value export—or, for a CommonJS `main` config
  without a `default` export, its CommonJS exported properties
  (`storybook-config`). The active sibling `preview` file in that config
  directory (first existing match in `.js`, `.ts`, `.jsx`, `.tsx`, `.mjs`,
  `.mts`, `.mtsx`, `.cjs`, `.cts`, `.ctsx` order) retains its default value
  export and Storybook project-annotation named value exports
  (`storybook-preview`), while shadowed previews and unrelated helpers remain
  dead. A non-declaration module with a default value export that matches a
  configured `main` file's static `stories` globs (including directory
  shorthands whose directory names contain dots, and with slash-sensitive `*`
  matching Storybook's picomatch semantics) retains its default export,
  `__namedExportsOrder`, and named value exports permitted by static
  `includeStories` and `excludeStories` (`storybook-story`); type-only exports,
  excluded helpers, modules without a default export, and unmatched story files
  remain dead. When a configured `main` file is missing, unreadable,
  unparseable, uses an unsupported or multi-argument config wrapper call,
  overwrites or mutates `module.exports`, or has dynamic or unreadable `stories`
  entries, the report sets `partial: true` with the reason in `incompleteFiles`
  and marks affected candidate exports `uncertain: true`. When a matched story
  file's meta export or `includeStories`/`excludeStories` filter cannot be
  statically evaluated, its default export and `__namedExportsOrder` stay
  retained while undecided named value exports are marked `uncertain: true`.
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
- C# and Swift declarations can have zero importers and still be unsafe to
  delete. A possible use in the declaring file (`same-file`) or an override
  (`csharp-override`, `swift-override`) makes an otherwise dead row uncertain.
  A Swift type alias uses its target and any generic arguments. Removing
  either type can break the alias even when no other file imports it.
- A member that matches a requirement by name can be called through a C#
  interface (`csharp-interface`) or Swift protocol (`swift-protocol`). This
  includes inherited requirements, Swift conformance added by extensions
  and C# partial types. A helper declared only in a protocol extension
  creates no requirement for a conforming type. When a base
  cannot be resolved, eligible members remain uncertain (`unresolved-base`).
  Swift’s `Sendable` marker has no member requirements.
- A Swift stored instance property may participate in `Codable`, `Encodable`
  or `Decodable` synthesis (`swift-codable`), including conformance added in
  an extension in the same target. Static and computed properties do not
  qualify. Custom coding logic can omit fields, so this is a possible use.
- A bound C# extension call counts its file (`importerCount`) once for the
  method and the declaring static class (`csharp-extension`) only for
  primitive receiver and argument types (`string`, `int`, `bool`, or `char`),
  including extension classes imported with `using static`. A call on an
  integer cannot keep a string extension alive, and numeric receiver
  conversions stay excluded. Non-primitive types, unresolved receivers,
  ordinary argument conversions (such as `char` to `int`), and competing
  viable overloads leave a candidate uncertain without inventing an importer
  count.

For TypeScript and JavaScript, imports, re-exports, `import()`, whole-module
`require()` and `import.meta.glob` count, so code behind a lazy page is not
reported dead. A glob counts as a load of every export of each file it matches;
with `{ import: "name" }` only that export counts. They count
conservatively: a runtime namespace import (`import * as ns`) or an `export *` barrel
keeps every forwarded named export marked `referenced` even when a specific
export is never read through it. A reference does not prove a read.

Type-only namespace imports in TypeScript and JSDoc count the members read
in types, including template interpolations. A whole-module type such as
`typeof import("./colors.js")` also reads names forwarded through star
exports. An explicit export shadows a forwarded name.

A JavaScript file can depend on a type only in a comment. Both
`@import { Credit as Balance } from "./ledger.js"` and
`@type {import("./ledger.js").Credit}` keep `Credit` live without counting
other exports from the same file. A `jsdoc-import` gap marks a partial report
when a type import is unsupported or its local target cannot be resolved.

An explicit name that the file is known not to export fails with exit 2 (and
Node `deadExports()` rejects) instead of looking dead. In TypeScript and
JavaScript, an explicit importer still identifies a removed export; wildcard
importers alone do not establish that a removed name existed. When a wildcard
re-export, incomplete CommonJS definition, partial language index, unread Rust
include, or Rust syntax outside the export index leaves a name unresolved, the
result carries `uncertain: true`, does not count toward `anyDead`, and exits 0.

For Rust, the export index covers item-level declarations and `pub` inherent
`impl` members — not enum variants or trait items (methods, associated types, or
associated constants). Files with `doc` attributes and strictly private `use`
items can still reject unknown item-level names, while files declaring public
enum variants or public trait items stay `uncertain` so those names are neither
rejected as nonexistent nor reported dead.

A Rust package can compile a file from the folder of another package, and the
path of that file cannot always be read. An export that such a file could use is
`uncertain`. It is not reported as dead, because removing it could break a build.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dead-exports.md)

Python imports count even for lowercase functions. For example, importing
`pack` from `helpers.picking` keeps it live. When the resolver reports a gap
such as a conditional module binding, the report is partial and unconfirmed
names are uncertain. They do not count toward `anyDead`.

A proven Python method call in another file counts toward `referenced` and
`importerCount`. If the only possible use of a method is a same-named call
through an unproven receiver, the method is `uncertain`. The partial report
lists the call's file and line with `unproven-python-receiver`. For example,
`Base().price()` keeps `Base.price` live, while `item.price()` alone cannot
establish which implementation runs.
