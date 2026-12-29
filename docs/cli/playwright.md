# `no-mistakes playwright`

Browser coverage depends on the relationship between application behavior and
assertions. The reports connect tests to routes, selectors and network calls.

A locally created test can change suite settings for native Playwright tests.
When an imported factory returns a Playwright test, its `.use()` options
can replace the page or the base URL. Relative visits in that suite then
stop proving coverage under the project base. The planner and `playwright related`
keep the original visit as a candidate. A middleware object with a `.use()`
method leaves Playwright coverage unchanged.

A literal browser visit can reach a page through a Next.js redirect or rewrite.
For example, with an app mounted at `/market`, a rewrite from `/old/:id` to
`/fruit/:id` sends `/market/old/42` to the app page for `/fruit/42`.
A direct visit to `/market/fruit/42` reaches the same page. A visit to
`/fruit/42` falls outside this mount. The edge keeps the URL the test opened. The
alias itself adds no new coverage requirement. A redirect that takes every
URL for a page removes that page from browser coverage. A redirect limited
to numeric IDs leaves a page that also accepts names reachable.
An earlier pattern can take precedence over a literal URL. Unrelated patterns
and options such as `output: "standalone"` and `headers()` preserve the other
mappings. Static export excludes server routing.

A change to the Next.js config selects specs that follow its aliases, including
visits that redirect off site or depend on a request header, cookie or query.
Those visits alone cannot prove coverage of the destination. A chain of
unconditional literal redirects credits the final page and keeps the original
URL. A cycle credits no page. A direct
visit also depends on the config when the page needs its mount prefix. Redirects run
first. A `beforeFiles` rewrite can override a page, an array or `afterFiles`
rewrite yields to static files, and a `fallback` rewrite also yields to dynamic
routes. When routing depends on request conditions or cannot be read, the
report names the config. An unreadable rule source alone leaves direct page
coverage and page-change selection intact. When a literal visit matches a
known source with an uncertain destination, the config change plan keeps the
spec without crediting a page. For a partially known visit, the plan warns
about possible omissions.

A direct, awaited call to an imported helper can cover the route it opens.
The reports preserve the calling test and its describe path through named
re-exports and barrels. A test can also store a page object in a local constant
before calling its navigation method. The constructor must bind the supplied
page to the field used for navigation.

When a local constant arrow function returns a URL template, a call such as
`page.goto(wing("silver"))` can identify a specific destination. Each call
uses its own string arguments and the definition in scope at that call.

For a project with `baseURL: 'https://example.org/docs/'`, a visit to
`guide` opens `/docs/guide`. When the Next.js app declares a literal
`basePath: '/docs'`, coverage and change plans credit `app/guide/page.tsx`.
The mount applies at a segment boundary. Paths outside it, such as `/guide`
and `/docs2/guide`, do not cover the mounted app. Projects with an origin-only
base URL keep their existing route matching.

Relative visits keep the project base through a re-export, a renamed import,
an empty extension or an extension that adds unrelated fixtures. A merged
test inherits the project page when every input preserves it. A replacement
page or context, or a fixture whose base cannot be read, leaves the visit
uncredited and produces a warning. Root-relative visits need no such proof.

With the same project, `test.use({ baseURL: 'https://example.org/cart/' })`
makes `page.goto('guide')` cover only `/cart/guide`. A file-level override
applies to the file. Inside `test.describe` it applies to that suite and its
descendants. A local constant, a TypeScript assertion or a fixture that
supplies one literal through `await use(...)` has the same result. With
`process.env.SITE ?? 'https://example.org/cart/'`, the actual base depends
on the environment, so coverage warns and leaves the relative visit uncredited.

Playwright’s own test and an extended test can set suite options with a local
or imported function that returns an object literal. An awaited call can also
supply the result of an async factory. An imported plain options object can set a
literal `baseURL` in its initializer. A later direct, top-level literal
assignment in the defining module takes precedence. Writes through an import,
a conditional alias or a helper parameter can invalidate that base.
A module loaded for side effects can also change an imported object before
`base.extend(options)` or `test.use(options)` reads it. Coverage warns and
withholds the relative visit. Plans retain the initializer and direct literal
base assignments as possible destinations. A spec that never loads the writer
can still rely on the initializer. Constant keys such as `locale`
leave the page alone. When an outer suite is uncertain, a nested literal
base remains a candidate for the test plan even when coverage cannot be
established.
If `cartTest.use(getOptions())`
sets the base to `https://example.org/cart/`, a relative visit to `tools`
can cover `/cart/tools` in that suite and its descendants. Sibling suites
keep their own base. A page replacement still applies when the same suite
or a nested suite sets a base, in either order. Locale- and storage-state-only
options keep the project base, including constant computed keys, conditional
branches and multiple spreads. An undefined, null or false branch supplies no
options. Plans retain the original project route so existing selections survive.
A visible page override in the argument, even in one conditional branch
or beside a computed spread, withholds project credit. In a factory return,
a literal base after a spread wins, so device presets stay quiet. A page
replacement hidden in an opaque spread can go undetected. An unreadable
computed key stays uncertain even beside a device preset or before a literal
base, since changing the base cannot restore a replaced page. A factory
parameter shadows a same-named module constant. A factory returning null or
false takes the fallback of `||`, while only null or undefined takes the
fallback of `??`.

A dynamic base, an indirect write to an imported page option or an indexed
lookup such as `options[environment]` leaves the relative visit uncredited
and warns at `.use()`. This includes writes inside control flow or functions,
alias writes, unknown keys, `delete` and `Object.assign`. Writes confined to
unrelated options such as `locale` leave the base unchanged.

Other unreadable options can warn at `.use()` while preserving route credit.
For example, a parameter or destructured value
passed to an extended test keeps the project visit. An opaque call passed
to Playwright’s own test still withholds that visit. Other uncertain cases
include computed initializers held in `let` bindings, even after reassignment, a held object written through a
property assignment through any of its aliases, opaque imported option
spreads, `config.options` and choices that could change the page or base. A computed key that cannot be read,
or that resolves to `baseURL`, warns; a constant computed key for a harmless
option does not. Only the right side of `&&` can supply settings. A bare
imported options object that cannot be read still warns on an unresolved
receiver such as a merged test. An unresolved receiver needs
evidence of page options before a computed call can warn. This keeps
`mockApi.use(handlers.users())` quiet. An assignment to a variable without a known initializer can still leave
project credit unchanged.

A wrapped config without a `basePath` keeps the full resolved path. When a
runtime value or an unknown spread could change which page opens, coverage
reports the uncertainty once at the config. Visits that reach the same page
either way still count. Plans warn about specs that might reach another page.

A module that does not parse does not end a report when only network calls are
read from it. The report names the file, because those calls are missing. A file
that is searched for selectors still has to parse. So does every file that a route
reaches when a test finds an element by its text.

Only confirmed selections count toward coverage. An uncertain match can
still identify a candidate for a test run.

If an inline project inherits an unknown directory, the standalone report
identifies `testDir`. Diagnostics distinguish writes, calls that may mutate
the configuration and later arguments to Playwright’s `defineConfig` that
may override it. A separate mode argument to a custom helper has no known
merge semantics, so project selection remains uncertain. A generator can
also expose the config through `yield` even when its body contains no
writes. The report cannot rely on the original settings in that case.

Named reports can exclude a config only when its name is known to differ.
A custom wrapper can change that name or supply one at runtime. Single-config
`check` rules follow wrapper factory chains to literal `projects` options, and
read-only validator calls whose bodies cannot write to the config do not count
as mutations.

| Topic | Outcome |
| --- | --- |
| [playwright check](playwright-check.md) | Coverage checks reveal routes and selectors that lack expected test evidence. |
| [playwright edges](playwright-edges.md) | Graph edges connect Playwright tests to routes and selectors, exposing the evidence behind coverage and impact reports. |
| [playwright related](playwright-related.md) | Route and component changes can affect browser tests that never import the source file. |
| [playwright tests](playwright-tests.md) | Each test groups its route, selector and fetch assertions. |

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/playwright.md)
