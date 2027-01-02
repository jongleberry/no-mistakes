# `playwright` command reference

Run `no-mistakes tests plan playwright --root . --changed-file next.config.ts`
to find specs that follow redirects or rewrites, including captured paths,
and direct visits that need the configured mount. Inspect
`playwright edges --root . --json` for the original URL and destination page.
Check `nextConfigWarnings` and the plan warning `playwright-next-config-unreadable`
before relying on missing edges (SvelteKit config warnings also appear in
`nextConfigWarnings` and as `playwright-sveltekit-config-unreadable`). Use a direct default or CommonJS object
export, optionally through a const declared immediately before the export.
An adjacent identity wrapper such as `const wrap = (config) => config` followed
by `export default wrap({ ... })` also works. Imported plugins are never run.
Return literal local paths from methods or arrows. Rewrites accept an array
or groups named `beforeFiles`, `afterFiles` and `fallback`. Explicit project
rewrites take precedence. Use the configured `basePath` on browser visits.
With `basePath: false`, a redirect must name the mount in its destination to
reach a local page. Next requires an external destination for such rewrites.

Use whole-segment captures such as `/old/:id` to `/fruit/:id`. A final `:slug*`
accepts zero or more segments, `:id+` requires at least one, and `:id?` accepts
zero or one. Numeric constraints `(\d+)` and `([0-9]+)` accept ASCII digits.
Follow the original URL through literal redirects to the last local page.
External redirects, cycles and rules with `has` or `missing` keep matching
specs in config plans without proving a visit to their destinations.
Check the plan warning before assuming the spec exercises a particular page.

For explicitly scoped route tests in Vitest, configure
[`tests.playwright.routeCoverageSources`](docs/configuration/integration-route-coverage.md).
Use imported helper ownership, exact routes, and the real runner project.
Do not add synthetic browser navigation or classify integration tests as
Playwright tests to satisfy the route gate.

Keep `projects` as an inline array of objects in standalone reports. TypeScript
`as` and `satisfies` wrappers preserve literal selection settings and do not
prevent errors for a dynamic project list.

## When to use

Place an explicit `projects` array after opaque root spreads so the selected
list is known. Standalone reports follow inline and local object spreads in
order. Keep spread sources immutable. Place literal `testDir` and `projects`
after computed keys and opaque spreads. Use literal matchers in place of
getters to avoid uncertain file selection.

For standalone project selection errors, use the fix for the reported cause.

- If a project already has an inline object but its directory is unknown,
  set a literal `testDir` after the last spread or computed key on that
  project, or on the root for projects that inherit it.
- Move writes to the exported config or its aliases into the initializer.
  Build the final `projects` array there instead of editing it later.
- Keep the config and its project objects out of calls that may mutate
  them. Compute the values first and use them in a fresh config object.
- A generator can yield a mutable alias. Pass it only the primitive values
  it needs so the config cannot escape through the iterator.
- Keep custom helper parameters such as a mode separate. If their effect is
  unknown, expose the final project settings in a static config.
- Combine config objects only for a confirmed Playwright `defineConfig`
  call, including an imported alias or namespace member. Set the final
  `projects` and `testDir` explicitly so later arguments cannot replace them.

Use `playwright check` before finishing any Next.js App Router or Playwright
work — it validates that configured routes and selectors are covered by tests.
It is run by `no-mistakes check` only when Playwright is configured in the
effective no-mistakes configuration — discovery accepts `.no-mistakes.yml`,
`.no-mistakes.yaml`, `.no-mistakes.json` and `.no-mistakes.jsonc`, optionally
merged with `.no-mistakes/` section fragments. An explicit `--config <path>`
selects one file and skips fragments. Call `playwright check`
directly when you need the gate regardless of global config.

Use `playwright related` to find Playwright tests that cover a changed page,
route, or selector-bearing component.

Use `playwright tests` to see what a specific test proves (routes hit, selectors
asserted, fetches made) before editing it or its coverage expectations.

## Shared options

All `playwright` subcommands accept:

- `--playwright-config <FILE>` — path to a Playwright config (repeatable for
  multiple configs).
- `--project <NAME>` — match the Playwright config file's top-level `name`.
  If the only loaded config has no top-level name, it selects an inner
  `projects[]` name instead. Multiple configs still need unique top-level
  names. This is not the `.no-mistakes.yml` `projects:` key; `--app` is.
- `--app <NAME>` — `.no-mistakes.yml` `projects:` key of the frontend app to
  analyze (matches the Node `app` option). Only needed with multiple `type:
  nextjs` projects when `tests.playwright.apps.<project>.project` is unset.
- `--root <PATH>` — project root.
- `--config <FILE>` — path to `.no-mistakes.yml`.
- `--json` — emit JSON output.
- `--assert-conditional-tests` — drop coverage from `Conditional` tests
  (`test.skipIf`, a non-literal first argument, and `if` / `&&` / ternary
  wrappers). Literal `test.skip` and `test.fixme` are `Skipped` and stay
  ignored unless `--allow-skipped-tests`.
- `--allow-skipped-tests` — let skipped tests count as coverage (default:
  skipped tests are ignored).
- `--assert-unique-test-ids` — fail on duplicate `data-testid` / `data-pw`
  selectors.
- `--assert-unique-html-ids` — fail on duplicate HTML `id` attributes.

## `playwright check`

Fail on uncovered routes or uncovered configured selectors. Duplicate selector
failures require `--assert-unique-test-ids` or `--assert-unique-html-ids` to be
set (they are not checked by default).

```sh
no-mistakes playwright check --json
no-mistakes playwright check --assert-unique-test-ids --json
```

Node API: `playwrightCheck(options)`.

If a shared helper carries a test ID argument, declare it under
`tests.playwright.selectors.wrappers` with its JavaScript `module`, imported
`export`, and zero-based `testIdArgument`. Static ESM named, aliased, default,
and namespace imports then count like `getByTestId(...)`. Unconfigured helper
calls remain hints; dynamic values, shadowed bindings, CommonJS, and helper-body
inference do not count.

## `playwright related`

For both `related` and `tests`, check each file against the project root.
A missing file unknown to Git gives `not a file`. A file with no coverage
edges can legitimately return an empty result.

Tests that cover a route or selector-bearing component.

```sh
no-mistakes playwright related web/app/users/page.tsx --json
no-mistakes playwright related src/components/Button.tsx --json
```

Node API: `playwrightRelated(options)`.

## `playwright tests`

Route, selector, and fetch assertions grouped by test.

```sh
no-mistakes playwright tests playwright/tests/users.spec.ts --json
```

Node API: `playwrightTests(options)`.

## `playwright edges`

Raw test-to-route and test-to-selector edges (useful for debugging missing
coverage or building external tooling). No positional file argument —
use `playwright tests <test-file>` to inspect a single test's assertions.

```sh
no-mistakes playwright edges --json
```

A navigated path whose interpolation is unresolvable at analysis time — a
template literal like `` `/user/${userId}` `` or a string concatenation like
`'/user/' + id` — is treated as a wildcard matching one dynamic route segment, so
it still produces a route edge to the `[param]` page (but never to a sibling
literal route such as `/user/settings`).

Node API: `playwrightEdges(options)`.

## Selector configuration

Playwright coverage is driven by `tests.playwright` in `.no-mistakes.yml`:

```yaml
tests:
  playwright:
    configs: playwright.config.mts
    frontendRoot: web/app # optional override; see "Frontend app resolution" below
    testIdAttribute: data-pw # the attribute getByTestId(...) resolves to
    selectors:
      testIds:
        - data-pw
        - data-testid
      htmlIds: false
    selectorRoots:
      - web
    selectorExclude:
      - "**/*.stories.tsx"
```

`frontendRoot` sets the root directory for App Router route discovery;
`selectorRoots` sets the directories scanned for test ID selectors. Neither is
required — see "Frontend app resolution" below for the defaults.

`testIdAttribute` sets the attribute that `page.getByTestId(...)` resolves to.
Set it when your Playwright config builds its options through a helper (e.g.
`defineConfig(createPlaywrightConfig({ ... }))`), so `testIdAttribute` is not
statically readable; otherwise coverage falls back to `selectors.testIds`. Without
either, `getByTestId`-based assertions against a non-`data-testid` attribute are
reported as uncovered.
Consult [tests.md](docs/configuration/tests.md)
for the full schema.

## Frontend app resolution

`playwright-coverage` and `playwright-unique-test-ids` need to know which
Next.js app a Playwright project exercises, to answer two questions:
where its routes live (`frontendRoot`, defaulting to `<root>/src/app` then
`<root>/app`, whichever exists) and where its testable selectors live
(`selectorRoots`).

Without Playwright settings in YAML, discovery scans only the route tree
for selectors. To include siblings such as `src/components`, set
`tests.playwright.selectorRoots` to include both directories. With explicit
Playwright settings, the default selector scope is the whole resolved app
package.

With exactly one `type: nextjs` project configured, both resolve
automatically. With more than one, each Playwright project needs an explicit
binding — an unbound rule with several candidate apps is a configuration
error, not a guess. With zero `type: nextjs` projects and no discoverable
`next.config.*` at all, no app can be resolved and both fall back to the
pre-multi-app defaults instead (`frontendRoot` = `app`, `selectorRoots` =
`[frontendRoot]`):

```yaml
projects:
  control-web:
    type: nextjs
    root: services/web
  agent-web:
    type: nextjs
    root: services/agent-web

tests:
  playwright:
    configs: playwright.config.ts

rules:
  # Default: bind via the rule's own `projects:` list.
  - rule: playwright-coverage
    projects: [control-web]
    tests:
      playwright: [control]
  - rule: playwright-coverage
    projects: [agent-web]
    tests:
      playwright: [agent]
```

Or bind per Playwright project directly, which also works without any
`rules[].projects` list:

```yaml
tests:
  playwright:
    apps:
      control:
        project: control-web
      agent:
        project: agent-web
```

`tests.playwright.apps.<name>` also accepts `frontendRoot`, `selectorRoots`,
`rewrites`, and `ignoreRoutes` overrides scoped to that one Playwright
project, taking precedence over both the resolved app's defaults and the
top-level `tests.playwright.frontendRoot`/`selectorRoots`. An entry that
sets `frontendRoot`, `selectorRoots`, and `rewrites` without `project` is
fully explicit and does not need a frontend app name.

Playwright `testMatch` / `testIgnore` accept static string globs, RegExp literals,
and mixed arrays. Regexes match absolute paths within `testDir`. Inspect aggregate
`check` warnings for unsupported matchers: they name the config and property line,
and coverage remains uncertain until those matchers use supported literals.
Inspect `possibleEdges` in `playwright edges --json` and `possibleTests` on
route, selector and fetch rows in `playwright check --json`. Confirm selection
with a matching literal and fully known exclusions before relying on a row.
Related-test queries and plans retain possible candidates.

Configure static client calls with [HTTP client helpers](docs/configuration/tests.md#http-client-helpers) so Playwright impact can follow backend route dependencies.
When a plan reports `playwright-http-helper-skipped`, check the call's file and line for its URL extraction reason.

When a plan reports `playwright-browser-setting-unreadable`, or `playwright check --json` returns `browserSettingWarnings`, the specs it names lost a match because `baseURL` or `testIdAttribute` cannot be read statically. Open the path without the origin (`/cart`), set `tests.playwright.testIdAttribute`, or use a literal value at the named line. The exit code does not change.

For a relative `page.goto('tools')`, import Playwright’s `test` directly or through named re-exports, `.extend({})`, unrelated fixtures or `mergeTests`. Keep the original page and context in every layer. Set `test.use({ baseURL: 'https://example.org/cart/' })` at file or describe scope. A local `const`, `as`, `satisfies` and `baseURL: async ({}, use) => { await use('https://example.org/cart/') }` work too. If a fixture replaces the page or context, or the base depends on an environment variable, verify the destination in Playwright. Use a root-relative path when the destination is independent of the base directory.

Use a trailing slash on a Playwright project `baseURL` when it names a directory. With `https://example.org/docs/`, `page.goto('guide')` opens `/docs/guide`. A literal `basePath: '/docs'` or a local string constant in the app's Next.js config maps that URL to `app/guide/page.tsx` even when another page matches the full path. An origin-only `baseURL` keeps the original matching behavior.

The analyzer follows the first config argument through nested wrappers. An absent `basePath` keeps the full path. If a runtime value or unknown spread makes the route ambiguous, check the single diagnostic at the Next.js config and the affected routes' `possibleTests`. Give `basePath` a literal value after any spread to remove the ambiguity. Visits that resolve to the same page keep their credit. Direct relative coverage requires the callback's Playwright page fixture. When a fixture or helper may override the project base, run the spec named by the planner warning.

For a local receiver such as `const cart = createCartTest()`, use an imported
factory with a single return of a Playwright test or `test.extend(...)`. Keep
the call at module scope. A call like `cart.use(makeOptions())` can replace
the project page or base URL when the imported options function returns a
literal object. Use parameterless, synchronous factories for both values.
Check the full URL when reviewing relative visits in that suite. The planner
and `playwright related` retain candidate tests even when the visit cannot
prove coverage.

When `dependents` or `dependencies` reports `playwright-navigation-limit`, run the named spec
even if no route edge points to it. The Playwright plan keeps that spec and
reports `playwright-navigation-unresolved` at the file level. To reduce the
work, narrow the helpers and page objects the spec passes to opaque code.

`no-mistakes tests plan playwright` follows navigation through page objects, `test.extend` fixtures, helpers and route constants, so these need no configuration. For `playwright-navigation-unresolved` at a suite `.use()` call, use a statically bound Playwright test object and literal options. For computed options, call a local or imported function with a single return of an object literal. Pass its result directly or through a local `const`. Both native and extended tests support `await getOptions()` for async factories. If a parameter or destructured binding triggers a warning, pass the factory result directly to `.use()`. For an imported object, keep a literal base in the initializer or assign it directly at module scope. The last direct literal in the exporting module wins. Avoid mutating an import in the spec or passing options to a helper that changes page settings. A nested readable base can still select the spec when an outer override is uncertain. Avoid writes through aliases, conditional or nested writes, dynamic keys, `delete` and `Object.assign` on page options. These uncertain changes warn and withhold relative coverage. Locale-only writes stay quiet, including `const key = 'locale'; options[key] = 'fr'`. The analyzer checks writes along the import and re-export chain. Check side-effect imports too. If a module the spec loads writes to the same imported object, pass a fresh literal to `base.extend()` or `test.use()` instead. When the imported receiver traces to a Playwright test, unreadable calls, mutable computed results, writes to a held object, opaque imported spreads, dot properties and conditional or logical alternatives that might change the page can warn, even for selected specs and regardless of which files changed. Constant computed keys for harmless options, and undefined, null or false branches, stay quiet; a computed key that cannot be read or resolves to `baseURL` warns. A bare unreadable import can warn even on a merged test. Combine harmless spreads and Playwright presets freely. Replace uncertain values with one readable factory or use a root-relative visit. Use a direct options object instead of `options[environment]`. For a warning at `goto` or a configured navigation helper, pass the call a [URL that static code defines](docs/cli/tests-plan.md#backend-changes-in-playwright-plans), or run the specs the message names. For coverage, `no-mistakes playwright edges` follows proven calls to imported helpers and page objects. See [imported navigation](rules/playwright-coverage.md#imported-navigation) for conditional calls and factory results.

`playwright-test-flow` also reads `tests.playwright.navigationHelpers`.
It follows readable implementations first. Otherwise a declared call counts
as one navigation on its single tracked page. Missing evidence of confirmation
or interaction leaves the flow incomplete.

If a helper delegates navigation to an npm package, list its call name in `tests.playwright.navigationHelpers`. Use `navigateTo` for any receiver or `navigation.navigateTo` to match that dotted name. Playwright plans read constants, loop values and templates at the call site.

When the signature is known, quote the helper name with its zero-based destination index, for example `navigationHelpers: ['visit[1]', 'router.open[0]']`. This reads only the second argument of `visit(page, url)` and the first of `router.open(url, options)`. Omit the index for variable signatures. An earlier unknown argument can then be a destination and trigger a warning. Repeated warnings for one helper list all affected call locations.

For SvelteKit apps (`@sveltejs/kit` in `package.json` or `kit` in `svelte.config.*`), Playwright plans automatically map `+page.*`, `+layout.*`, `+server.*`, `+error.svelte`, hooks, param matchers, and imports from `.svelte` route components to specs through page visits (`page.goto`, link clicks, URL assertions, and configured `navigationHelpers`), honoring route groups, optional/rest/matcher/escaped segments, `+page@layout` resets, `kit.files.routes`, `kit.files.hooks`, and `kit.paths.base`. `request.get(...)` and other `APIRequestContext` calls are not linked. When a `svelte.config.*` setting cannot be read statically, inspect `nextConfigWarnings` in Playwright reports or the `playwright-sveltekit-config-unreadable` plan warning and use literal values if you want narrower plans.
