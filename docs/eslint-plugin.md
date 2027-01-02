# ESLint And Oxlint Plugin

Install the plugin, then choose the preset that fits the repository policy:

```sh
npm install --save-dev eslint-plugin-no-mistakes
```

```js
const noMistakes = require("eslint-plugin-no-mistakes");

module.exports = [
  {
    plugins: { "no-mistakes": noMistakes },
    rules: noMistakes.configs.strict.rules,
  },
];
```

Oxlint loads the same ESLint plugin through `jsPlugins`:

```json
{
  "jsPlugins": ["eslint-plugin-no-mistakes"],
  "rules": { "no-mistakes/playwright-literals": "error" }
}
```

Bun 1.5 and later support the plugin in `bun lint`. Install the package, then
load it through `bunfig.toml` and enable its rules by name:

```toml
[lint]
plugins = ["eslint-plugin-no-mistakes"]

[lint.rules]
"no-mistakes/playwright-literals" = "error"
```

`bun lint` parses with Bun's parser, including when an ESLint configuration
names `@typescript-eslint/parser`; rules do not receive typescript-eslint parser
services there and keep their best-effort behavior. The plugin does not rewrite
node locations for Bun, so two host differences are visible in diagnostics:
Bun's `Program` range starts at the first token rather than the first line of a
file with leading comments, and Bun rejects a non-literal `import()` specifier
that typescript-eslint accepts. When an ESLint or oxlint configuration is
present, `bun lint` follows that host's configuration mode; the `bunfig.toml`
form above is the supported Bun-native configuration.

## Presets

| Preset                           | Contents                                                                                                                                                                |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `noMistakes.configs.recommended` | Static fetches, direct TypeScript APIs and const identities, basic selector safety, no property deletion, no exported never placeholders, and ReactNode nullish safety. |
| `noMistakes.configs.strict`      | Recommended plus stricter Next.js, Playwright, React, test-state, mock-file, delayed-rejection, and array-await rules.                                                  |

## Editor suggestions

`no-localhost-env-fallback` offers to remove the loopback default. Validate the remaining value before using it.

`async-call-disposition` offers a
`void` prefix for a bare configured promise; `async-try-catch-return-await`
offers `await` before a returned promise expression inside `try` when that
`catch` calls a configured handler. Neither suggestion
decides whether detaching or catching the work is semantically correct, so
review it before applying.

## Rule options

Rules omitted below have no options. Per-rule pages show valid and invalid code
and point to related rules.

### `async-call-disposition`

`targets` is an array whose objects may set `sourceSpecifierPatterns?: string[]`
and `calleeNamePatterns?: string[]`.

`awaitingConsumers` optionally declares imported APIs that adopt returned callback
promises. Entries require `sourceSpecifierPatterns`, `calleeNamePatterns`, and
at least one callback contract: `callbackArgumentIndexes` (distinct nonnegative
zero-based integers), or `callbackArgumentProperties` (objects with an
`argumentIndex` and distinct `propertyNames` for fresh dependency objects). Only
those callback slots or properties gain the trusted return disposition. Inline callbacks, unchanged
`const` callback bindings, and function declarations with no reassignment qualify;
every call argument use of a named callback must adopt its returned promise.
Stable same-file consumers can also prove adoption by awaiting every invocation
of their callback parameter. Resolvable named imports prove that adoption from
the implementation, including in Oxlint `--type-aware` mode, which does not
expose a TypeScript program. Without that program, `export default`, `export *`,
and `module.exports` stay unproven. A `require()` consumer stays unproven in
either mode. Missing bodies, unresolved imports, `noResolve`, writes, and
escaping implementations stay unproven. Unknown consumers keep reporting.

For the cross-file source proof, install TypeScript 6 with
`npm install --save-dev typescript@6`. TypeScript 5 also satisfies the optional
peer range (`>=5 <7`). TypeScript 7 does not expose the JavaScript compiler API
from `typescript`, so installing it alone leaves imported callbacks unproven.
`@typescript-eslint/parser` is optional: when absent, the proof parses supported
source syntax with `ts.createSourceFile`, without constructing a TypeScript
program. In TypeScript-only mode, an `enum`, a `class`, labels, and the other
cases in
`test-cases/eslint-plugin/async-call-disposition/fixture/optional-peers/unsupported/`
stay unproven, while the same consumer is silent when the parser is installed.
With no TypeScript peer, missing or incompatible tooling, or an unsupported
compiler version, dependent calls retain conservative findings. Same-file
proofs and configured contracts still work without either optional peer.

### `async-try-catch-return-await`

`handlers` is an array whose objects may set `sourceSpecifierPatterns?: string[]`
and `calleeNamePatterns?: string[]`.

### `require-options-on-imported-call`

`targets` is an array whose objects set `optionsPosition` (one-based),
at least one of `requiredProperties: string[]` or `forbiddenSiblingOptions`, and
one selector kind. Imported targets set
`sourceSpecifierPatterns: string[]` and `calleeNamePatterns: string[]`. Global
targets set `globalNamePatterns: string[]`. Local targets set
`localNamePatterns: string[]` (matches parameter bindings and names
destructured from a parameter, never imports or globals). Spelling targets set
`identifierNamePatterns: string[]` (matches any direct call by that name,
whatever it is bound to). Receiver-shaped
targets set `calleeNamePatterns` and `receiverPatterns: string[]` (`*` is one
dotted segment, `**` is any prefix; a `**` glob with a named suffix such as
`**.responses` also matches when rooted at a call result, an awaited call,
`this`, a computed lookup, a logical expression, or a conditional expression). A pattern that starts with `/` is a
wrapped regex
and cannot contain an unescaped `/` (`/^@acme\/http$/` is valid;
`/^@acme/http$/` and `/abs/**` are rejected). Optional
`propertyMatch?: "any" | "all"` defaults to `"any"`. Optional
`forbiddenSiblingOptions` forbids `forbidProperty` when `whenProperty` (optionally
under a nested `objectPath`) has an exact literal `whenValue` (`string | number |
boolean | null`). Set `forbiddenSiblingOptions` at the top level to check every
object literal in scope, including conditional values and conditional object
spreads, independently of call targets. Optional per-target
`message` or top-level `message` replaces the report text.
`checkedPathPatterns?: string[]` limits files (empty checks every
file) and `allowedPathPatterns?: string[]` skips matches. Empty `targets`
disables call checks. A required property whose statically visible value is
definitely `undefined` does not count. A later spread does not erase an
earlier explicit key.

### `module-mock-boundary`

The schema accepts an object: `internalSpecifiers?: string[]`,
`includePathPatterns?: string[]`, `excludePathPatterns?: string[]`,
`requireLiteralSpecifiers?: boolean` (default `true`),
`baseline?: [string, string, number][]`, `integrationExports?: object`
(including `extensions`, `specifierPrefix`, `specifiers`, `markerRegex`,
`sourcePathTemplates`, and `reexportExtensions`), and
`unanalyzable?: "finding" | "ignore"` (default `"finding"`).

### `module-mock-preserve-exports`

The schema accepts an object: `internalSpecifiers?: string[]`,
`includePathPatterns?: string[]`, `excludePathPatterns?: string[]`,
`baseline?: [string, string][]`,
`preservingHelpers?: { source: string; imported: string }[]`, and
`unanalyzable?: "finding" | "ignore"` (default `"finding"`). Same-file helpers
that plainly return or spread the real module are followed automatically;
imported helpers must be named in `preservingHelpers` by `source` and `imported`
export name. The plugin exports `ModuleMockPreserveExportsOptions` and
`ModuleMockPreservingHelper`.

### `nextjs-no-manual-script-tags`

`allowInlineScriptIds?: string[]` and `allowInlineScriptIdPatterns?: string[]`
exempt a raw `<script>` only when it also has `dangerouslySetInnerHTML`.
Both default to no exemptions. Literal `type="application/ld+json"` and
`type={"application/ld+json"}` tags are allowed by default, including an `as`
or `satisfies` wrapper around that literal or an allowed `id`. A spread after the type is not exempt.
`unanalyzable?: "finding" | "ignore"` defaults to `"finding"`. Outside `app`
and `pages`, a non-static `require`, `import()`, or `import = require` reports
on each raw `<script>`. A static `require("next/…")` or
`import Name = require("next/…")` counts as a Next.js file.

Set `structuredDataComponent?: string` to recommend a project component for
JSON-LD, or `structuredDataMessage?: string` for a custom diagnostic. Both
accept nonempty strings; either enables raw JSON-LD reports, and the custom
message wins when both are set. Inline-id exemptions do not bypass this
opt-in. Scope adoption with flat-config `files` and `ignores`, including an
ignore for the wrapper implementation. See the
[rule options and example](../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/nextjs-no-manual-script-tags.md#options).

### `no-banned-import-outside-allowed-paths`

`checkedPathPatterns?: string[]`, `allowedPathPatterns?: string[]`, and
`bannedImports` is an array of objects with `module: string` and
`names: string[]`. `"default"` in `names` denotes direct default-export calls,
including `.default()`.

### `no-global-fetch-outside-helper`

`checkedPathPatterns?: string[]` and `allowedPathPatterns?: string[]`.

### `no-object-mutation`

Deprecated with no replacement; existing configured findings are unchanged. See
the [migration guide](migrations/deprecated-surfaces.md).

Opt-in. Not enabled by `configs.recommended` or `configs.strict`. `module`,
`imported`, `parameters`, and `calls` default to `true`. `allowThis` defaults
to `true` (class `this` writes are allowed). `allow` is a `string[]` of root
names or dotted paths.

### `no-inline-noop-promise-catch`

`checkedPathPatterns?: string[]` and `allowedPathPatterns?: string[]` scope
files (empty `checkedPathPatterns` checks every file).
`allowedCalleeNamePatterns?: string[]` skips matching originating call names.

### `no-fixed-string-catch-report`

Opt-in rule (not enabled by `configs.recommended` or `configs.strict`) for a
`catch` clause that calls a configured reporter with only fixed strings and
never uses the caught error. Accepts `reporters` (shorthand callee strings,
`{ callee, message? }`, or `{ source, imported, member?, message? }`), optional
fallback `message`, `checkedPathPatterns?: string[]`, and
`allowedPathPatterns?: string[]`. An omitted or empty `reporters` list disables
the rule. `checkReporterArguments?: boolean` (default `false`) judges only the
reporter call's own arguments, even when the error is logged or rethrown. See
[the rule reference](eslint-rules/no-fixed-string-catch-report.md).

### `playwright-assertion-timeout-cap`

`max?: number`; default `10000` milliseconds.

### `playwright-consistent-attribute`

`selectorAttributes?: string[]` (default `["data-testid", "data-pw"]`) and
`canonicalAttribute?: string` (default `"data-pw"`).

### `playwright-defaults`, `playwright-no-empty`, `playwright-prefer-get-by-test-id`, and `playwright-unique`

`selectorAttributes?: string[]`; default `["data-testid", "data-pw"]`.

### `playwright-no-meta-chord`

Use `registrationPackages` to select the Playwright test providers for portable specs. `pageCallbackFixtures` extends the check to pages supplied by callback fixtures. See [the opt-in rule](eslint-rules/playwright-no-meta-chord.md).

### `test-no-async-to-throw`

Identify async operations by module `source` and export `name` in `asyncImports`, or by pattern in `asyncImportPatterns`. `asyncCallNamePatterns` covers reserved call names on injected helpers. See [the opt-in rule](eslint-rules/test-no-async-to-throw.md).

### `playwright-no-voided-locator`

Opt-in. Reports Playwright locators discarded by `void` or a bare expression
statement. Use `registrationPackages` to select fixture modules. See [the rule reference](eslint-rules/playwright-no-voided-locator.md).

### `playwright-literals`

`selectorAttributes?: string[]` (default `["data-testid", "data-pw"]`),
`allowDefaultedProps?: boolean` (default `true`), and
`allowStaticTemplates?: boolean` (default `false`).

### `playwright-naming-convention`

`selectorAttributes?: string[]` (default `["data-testid", "data-pw"]`) and
`pattern?: string` (default `^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$`).

### `playwright-assert-after-navigation`

`registrationPackages` selects exact registrar imports and defaults to `["@playwright/test"]`.

Opt-in. Requires an awaited web-first assertion or URL wait after navigation
in direct callbacks registered with the imported Playwright `test`.
Use the [Rust check](rules/playwright-test-flow.md) for shared fixtures and
imported page objects. See the [ESLint rule](eslint-rules/playwright-assert-after-navigation.md).

### `playwright-require-interaction`

`registrationPackages` selects exact registrar imports and defaults to `["@playwright/test"]`.

Opt-in. Requires a user action in direct callbacks that call `page.goto`.
Use `allowTags` to set the literal tags that opt out on tests or enclosing
suites. The default is `["@smoke"]`. The lint skips tests with an applicable
direct `beforeEach` or `beforeAll` hook. Use the
[Rust check](rules/playwright-test-flow.md) for shared fixtures and imported
page objects. See the [ESLint rule](eslint-rules/playwright-require-interaction.md).

### `playwright-no-absence-only-assertions`

Opt-in. Not enabled by `configs.recommended` or `configs.strict`. Reports
Playwright tests whose only assertions check element absence (`toHaveCount(0)`,
`toBeHidden()`, `not.toBeVisible()`, `not.toBeAttached()`, or their
`{ visible: false }` / `{ attached: false }` forms). `expect(page).toHaveURL(...)`
and unrelated value or promise assertions (`toBe`, `toEqual`, `toBeOK`,
`.resolves` / `.rejects`) do not count as positive UI assertions, and absence
assertions in enclosing same-file `beforeEach` hooks are included.
`registrationPackages?: string[]`
defaults to `[]` and admits additional modules exporting Playwright `test`,
`expect`, or `mergeTests`. `positiveAssertionHelpers?: string[]` defaults to `[]`
and names helper functions or methods that perform positive UI assertions. The
plugin exports `PlaywrightNoAbsenceOnlyAssertionsOptions`. See
[the rule reference](eslint-rules/playwright-no-absence-only-assertions.md).

### `playwright-no-browser-new-page`

Opt-in. Not enabled by `configs.recommended` or `configs.strict`.
`fixtureName?: string` defaults to `"page"` and names the shared page fixture
recommended in diagnostics. `browserFixtureName?: string` defaults to
`"browser"`. `registrationPackages?: string[]` defaults to `[]` and admits
additional modules exporting Playwright `test` and `mergeTests`.
`unanalyzable?: "finding" | "ignore"` defaults to `"finding"` so uncertain
fixture, browser, or callback shapes report instead of silently passing.
Passing `browser` to an imported helper stays silent, including static
CommonJS `const` bindings, destructured helpers and namespace members.
`message?: string` customizes definite `browser.newPage()` diagnostics. The
plugin exports `PlaywrightNoBrowserNewPageOptions` and
`PlaywrightRuleUnanalyzable`. `PlaywrightNoBrowserNewPageUnanalyzable` is a
deprecated alias of that type and is removed in 0.111.0. See
[the rule reference](eslint-rules/playwright-no-browser-new-page.md).

### `playwright-no-hoisted-unique-token`

`tokenFactories: string[]`; no default — the rule is inert until configured.

### `playwright-no-raw-scroll-pagination`

`cursorParams?: string[]` (default `["after", "cursor"]`),
`scrollHelper?: string` (default `""`), and optional
`sentinelLocatorNames?: string[]` and `sentinelTestIds?: string[]` to check
`scrollIntoViewIfNeeded()` on configured pagination sentinels.
See [the rule reference](eslint-rules/playwright-no-raw-scroll-pagination.md).

### `playwright-no-swallowed-visibility`

Opt-in. Not enabled by `configs.recommended` or `configs.strict`. `methods`
replaces the default `isVisible`, `isHidden`, `isEnabled`, and `isChecked`
list. `message` replaces the report text. File scope stays on the flat-config
`files` glob. See [the rule reference](eslint-rules/playwright-no-swallowed-visibility.md).

### `playwright-require-exported-component-attribute`

`attributes?: string[]` (default `["data-pw"]`), `componentNamePattern?: string`,
`components?: string[]`, `ignoreComponents?: string[]`, `wrappers?: string[]`,
`allowSpreadAttributes?: boolean` (default `false`),
`exportTypes?: ("named" | "default")[]`, and `checkAnonymousDefault?: boolean`.

### `playwright-require-interactive-test-id`

`selectorAttributes?: string[]` (default `["data-testid", "data-pw"]`) and
`interactiveComponents?: string[]`; component entries may be exact names or
`/regex/` strings. `slotProps?: string[]` defaults to `["asChild"]`; `[]` disables
slot recognition. A configured slot component's literal selector covers one
direct JSX child. Missing or nonliteral slot selectors are reported on the parent.

### `postgres-cursor-call-contract`

`modules: string[]`, `executors: string[]`, `include?: string[]`,
`exclude?: string[]`, `includeFiles?: string[]`, `annotation?: string`,
`sqlTagModules?: string[]`, and `trustedSqlTags?: { module: string, name: string }[]`
(default empty). Empty `modules` or `executors` disables the rule;
`include` defaults to `**/*.{ts,mts,tsx,js,mjs}` and `sqlTagModules` to
`["sql-template-strings"]`. `trustedSqlTags` trusts a named import of `name` from
`module` or a subpath of `module`, including a rename. A default import is not
enough, and a shadowed or rebound local fails closed.

The check rule `postgres-require-query-annotation` accepts any tagged template
at `effort: low` when the first quasi begins with a literal named block comment.
The tag's import form and identity are not checked. In that rule only,
`trustedSqlTags` is deprecated and ignored at low effort, with a configuration
warning; its max-effort behavior and use by other SQL rules are unchanged. See
the [rule reference](../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-require-query-annotation.md#effort).

### `postgres-no-async-sql-builder`

Opt-in and inert until configured. Not in `configs.recommended` or
`configs.strict`. No autofix and no editor suggestion. `builders` is an array
of `{ names?: string[], callees?: string[], source?: string }`. `names` selects
async functions by local name. `callees` selects async functions that return
those calls or tagged templates. `source`, when set, limits `callees` to a
named import or namespace member from that exact module. The rule tells you to
remove `async` only when every return is a judged SQL string, a module-level
`const` string or no-substitution template, or a configured tag
(not a call such as `sql(id)`, and not a tag placeholder such as `${id.x}`)
and the visible contract allows that synchronous return. Otherwise it
abstains, including for a class member, an interface member, or an object
property. To get a judged report, move the builder to a local non-exported
`async function` that returns a literal, a module-level `const` string, or a
configured tag. It also abstains when a caller parameter or bound local is untyped,
`Promise`-typed, `any`, `unknown`, `object`, a Promise-compatible type
literal, or unresolved, and when the result is only tested for truthiness.
See
[the rule reference](eslint-rules/postgres-no-async-sql-builder.md).

### `postgres-no-correlated-sql-builder`

Opt-in and inert until configured. Not in `configs.recommended` or
`configs.strict`. No autofix and no editor suggestion. `builderMethods` is the
list of builder method names, and `tagNames` is the list of SQL tag
identifiers. Both must be non-empty. `fluentMethods` is optional and defaults
to `["append"]` (`SQLStatement.append` in `sql-template-strings` returns
`this`), resolving fluent chains on one named builder back to its root
identifier; set `fluentMethods` for another builder library or `[]` to disable
chaining. The plugin exports `PostgresNoCorrelatedSqlBuilderOptions`. A
repeated `if` that appends a string,
untagged template, or configured tag to one builder for one selector suggests
one switch that returns a complete statement and throws in `default`.
See
[the rule reference](eslint-rules/postgres-no-correlated-sql-builder.md).

### `postgres-no-executor-adapter`

`importSpecifier?: string` (default empty),
`executorNames?: string[]` (default empty without a module; `["query", "read", "write"]` with a module),
`executorFactoryNames?: string[]` and `executorTypeNames?: string[]` (default empty;
scoped executors that also match imports from `importSpecifier` subpaths and relative imports that resolve into that package, see the [migration notes](migrations/explicit-postgres-executors.md#scoped-executors)),
`trustedSqlTags?: { module: string, name: string }[]` (default empty; tags whose
templates expose SQL in `"forwarding-only"` mode), and `mode?: "all" |
"forwarding-only"` (default `"all"`; that mode reports a call that omits an
optional field, such as `put(tx, { id: row.id })`. The opt-in mode reports
forwarding callbacks and hidden SQL paths, and treats that omission as
undefined). See the [rule reference](eslint-rules/postgres-no-executor-adapter.md).

`nonWritingCallees?: { module: string, export: string }[]` defaults to empty.
Each `module` and `export` pair trusts the exact named import or `export: "default"`
import as non-writing in typed forwarding-only proofs. Stable typed assertion
predicates also preserve otherwise proven bind-value projections. Unknown callees,
unsafe arguments, captures, and writes remain unproven; see the rule reference for
the trust boundary.

### `postgres-no-manual-transaction`

`taggedExecutorNames` selects named imports that execute parameterized templates.
`rawQueryMethods` selects methods on those tags whose first argument is SQL.
Both lists default to empty. Leave the tag out of `executorNames` when direct
calls build fragments. Set `transactionHelper` to the helper name to recommend
instead of the default `withTransaction / withTransactionOptions`.

`importSpecifier?: string` (default empty),
`executorNames?: string[]` (default empty without a module; `["query", "read", "write"]` with a module),
`executorFactoryNames?: string[]` and `executorTypeNames?: string[]` (default empty;
scoped executors that also match imports from `importSpecifier` subpaths and relative imports that resolve into that package, see the [migration notes](migrations/explicit-postgres-executors.md#scoped-executors)),
`trustedSqlTags?: { module: string, name: string }[]` (default empty; accepted so a
shared executor configuration validates; this rule still reads every tagged template), and
`owners?: string[]`.

### `postgres-no-nonliteral-sql-registry-key`

Opt-in. Not in `configs.recommended` or `configs.strict`. No autofix and no
editor suggestion. `importSpecifier` selects the executor module.
`executorNames` defaults to `["query", "read", "write"]` when that module is
set. `executorFactoryNames` and `executorTypeNames` also identify scoped
receivers; both default to `[]`. `trustedSqlTags` accepts shared `module` /
`name` entries and defaults to `[]`. With a module, `.query` needs a proven
receiver. A non-literal key into a `const` object of identifier strings, used as
that executor's SQL argument, suggests a switch with one `return` per entry
and a throwing `default`. See
[the rule reference](eslint-rules/postgres-no-nonliteral-sql-registry-key.md).

### `no-unbounded-drain-loop`

Require a maximum batch count or deadline when a database loop only stops
on an empty result. Enable it with the executor import options in the
[rule documentation](eslint-rules/no-unbounded-drain-loop.md).

### `postgres-no-unbounded-query-fanout`

`importSpecifier?: string`, `executorNames?: string[]`,
`executorFactoryNames?: string[]`, `executorTypeNames?: string[]`,
`trustedSqlTags?: { module: string, name: string }[]` (default empty; accepted so a
shared executor configuration validates; this rule still reads every tagged template), and
`chunkFunctionNames?: string[]` (default `["chunkArray"]`),
and `transactionCallbackNames?: string[]` (default empty).

Set `transactionCallbackNames` to check literal `Promise.all([...])` batches
whose helper calls share one configured transaction callback executor. A query
inside a mapped call to one of these names is reported too, because a
transaction wrapper is not a
[limiter](eslint-rules/postgres-no-unbounded-query-fanout.md#limiters).

The Rust-only `reportUnmatchedExecutorNames` option (reports configured executor
names no scanned file imports) is not available in these ESLint rules: they run per
file and cannot know a name never matched anywhere. See the
[migration notes](migrations/explicit-postgres-executors.md#reporting-unmatched-names).

### `postgres-no-external-call-while-holding-client`

Opt-in. Reports awaited calls to `fetch` or to a client from `bullmq`,
`ioredis`, `redis`, `@valkey/valkey-glide`, `@aws-sdk/client-s3`, or `openai`
while a pooled client is still held from a straight-line `pool.connect()`, a
configured `checkoutHelpers` call (including with an imported pool), a
configured `transactionHelpers` callback, or a configured `transactionFactories`
handle (`await using` or plain `const`/`let`, ending on scope exit, an awaited
ending method defaulting to `commit`/`rollback`, `release()`, or the disposer).
`externalModules?: string[]` adds exact module names to that list.
`allowModules?: string[]` removes names from it. `allowReceivers?: string[]`
names callee or receiver identifiers that stay quiet, such as a cheap local
logger. `checkoutHelpers?: string[]` names checkout helpers whose return value
holds a client until `release()`. `extraModules?: string[]` adds exact `Pool`
module names to `pg`. `poolFactories?: string[]` names calls that return a pool.
`transactionFactories?: PostgresTransactionFactory[]` names imported factories
by `module` and `export` with optional `endMethods` (default `["commit", "rollback"]`)
and optional `poolArgument`.
Entries share their shape with `postgres-explain-write-rollback`, so
`rollbackOnDispose` and `clientProperty` are accepted and have no effect here.
`transactionEndHelpers?: PostgresTransactionEndHelper[]` names imported functions
by `module` and `export` that commit or roll back the transaction at
`transactionArgument` (default `0`) on every returning path before the returned
promise resolves; only an awaited call on a transaction handle ends the hold.
Relative `module` paths (starting with `./` or `../`) resolve against the
linter working directory and must match the resolved import path exactly; bare
specifiers match only the exact specifier string.
`transactionHelpers?: string[]` names calls whose callback holds a client; the
default is none. A helper imported from another file stays quiet unless its
module is external. See
[the rule reference](eslint-rules/postgres-no-external-call-while-holding-client.md).

### `postgres-no-pool-query-while-holding-client`

Opt-in. For a plain `pool.connect()` checkout (including inside bare blocks),
checks straight-line statement lists only and skips a branch, loop,
`try`/`finally`, or helper body; in a configured `transactionHelpers` callback,
`if` and `try` blocks are scanned and the hold carries past loops and `switch`,
while loop and `switch` bodies are not scanned.
`checkoutHelpers?: string[]` names helpers this file does not define
that may check out a connection. `extraModules?: string[]` adds exact `Pool`
module names to `pg`. `poolFactories?: string[]` names calls that return a
pool, including an imported factory. `transactionHelpers?: string[]` names
calls whose callback holds a client; the default is none. A helper imported
from another file stays quiet unless one of those options names it. See
[the rule reference](eslint-rules/postgres-no-pool-query-while-holding-client.md).

### `postgres-pool-requires-error-listener`

Opt-in. `extraModules?: string[]` defaults to `[]` and adds exact compatible
module names to the built-in `pg` module. A pool needs a same-module
`on("error", ...)`, `once`, or `addListener` registration on its own binding or
class member. Both ECMAScript imports and literal CommonJS `require` calls are
supported. See [the rule reference](eslint-rules/postgres-pool-requires-error-listener.md)
for supported patterns and fixes.

### `react-form-locks-fields-while-saving`

This opt-in rule adds `fieldComponents` and `buttonComponents` to native
controls. Both default to empty arrays. `busyWords` replaces the default
request words (busy, saving, pending, submitting and loading). All three
options are arrays of strings.

### `react-no-nullish-react-node`

`unanalyzable?: "finding" | "ignore"` defaults to `"finding"`. A ReactNode
import that cannot be resolved reports instead of passing silently.

### `react-no-use-promise-resolve`

`unanalyzable?: "finding" | "ignore"` defaults to `"finding"`. A
`use(Promise.resolve(...))` call whose import cannot be resolved reports
instead of passing silently. `require("react")` and
`import React = require("react")` are runtime `use` bindings.

### `react-result-message-needs-live-region`

This opt-in rule needs `resultClasses` to identify result text.
`alertComponents` names components that announce their children.
Both options take arrays of strings. Neither has built-in names.

### `server-require-nullable-fetch-wrapper`

`includePathPatterns?: string[]`, `excludePathPatterns?: string[]`,
`getterCalleePatterns: string[]`, `requiredWrapperCallee: string`,
`nullableReturnTypeNames?: string[]`, `inferNullableFromTopLevelEntityPath?: boolean`
(default `false`), `topLevelEntityPathPatterns?: string[]`, `getterPathPatterns?: string[]`,
`getterPathPatternsOnlyForInferred?: boolean` (default `false`), and
`unanalyzable?: "finding" | "ignore"` (default `"finding"`). Set
`getterPathPatternsOnlyForInferred` to `true` to apply URL patterns only when
the file path implies nullability. A nullable return annotation then requires
the wrapper even for a dynamic or unmatched URL. Exported functions
passed to `cache` from `"react"` (including aliased, namespace, default, and
CommonJS imports, plus transparent TypeScript wrappers and `.call`/`.apply`) are
checked using the inner function's nullable return type.

### `test-no-config-mirror-assertion`

Opt-in. `fixtureDirs` (`string[]`, optional) replaces the default
`["fixtures", "__fixtures__", "test-cases"]` segment list treated as test
fixtures. `parsers` (`{ module: string; name: string }[]`, optional) registers
additional parser imports by `module` specifier and export `name` alongside
`JSON.parse`, `yaml`, and `js-yaml`.
Reports tests that read a static non-fixture file only to assert literals in its
text or parsed fields; exempts cross-file invariants, executed scripts, fixtures,
and files written by the test. `no-mistakes-disable-*` directives require a
nonempty reason after `--`. The plugin exports `TestNoConfigMirrorAssertionOptions`
and `TestNoConfigMirrorParser`. See
[the rule reference](eslint-rules/test-no-config-mirror-assertion.md).

### `test-no-fixed-temp-paths`

Opt-in. Reports fixed temporary paths at known Node filesystem or process
sinks. A local `const` alias can supply a path argument or the root of a
`path.join` or `path.resolve` call. Unique-directory prefixes, including
disposable variants, are allowed. Files that mock the filesystem with
`jest.mock` are exempt. `vi.mock` does not exempt `require()`-based calls.
`unanalyzable?: "finding" | "ignore"`
defaults to `"finding"` when an `fs` binding comes from a non-static
`require`. See
[the rule reference](eslint-rules/test-no-fixed-temp-paths.md).

### `test-no-nullish-tolerant-assertion`

Opt-in syntactic rule (no options) with ESLint and Oxlint parity. Reports
`nullish-membership` (`expect([..., null/undefined]).toContain(...)` or
`.toContainEqual(...)` mixing nullish and concrete members),
`nullish-disjunction` (`expect(x === undefined || ...)` or `x == null` /
`typeof x === "undefined"` disjunction asserted true/truthy),
`constructed-instanceof` (`expect(new ...).toBeInstanceOf(...)`),
`resolves-not-to-throw` (`expect(...).resolves.not.toThrow()`), and `same-call`
(`expect(fn(args)).toBe(fn(args))`). Disable comments require a non-empty
`-- <reason>`. See
[the rule reference](eslint-rules/test-no-nullish-tolerant-assertion.md).

### `test-no-shared-state`

`allowBeforeAllAssignments?: boolean` (default `false`) and
`unanalyzable?: "finding" | "ignore"` (default `"finding"`).

### `test-no-skips`

Enable this single-file rule in a flat-config block with explicit test `files`
globs. It reports Vitest/Playwright skip, conditional, focus, pending, and fixme
modifiers, bound Vitest context `skip()` calls, and Playwright `skip` / `fixme`
declaration annotations. `allow` defaults to `[]` and accepts `skip`,
`skipIf`, `runIf`, `only`, `todo`, and `fixme`. Same-file `.extend()` fixture
wrappers stay bound; `testModules` names import specifiers whose exported
`test` is Playwright's, matching the specifier as written.
`unanalyzable?: "finding" | "ignore"` defaults to `"finding"`.
See [the rule reference](eslint-rules/test-no-skips.md) for import matching,
table callbacks, configuration, and `no-mistakes` suppression directives.

### `test-no-style-class-assertion`

Opt-in with no rule-local options. Reports Vitest and Jest assertions on
`className`, `toHaveClass(...)`, `classList.contains(...)`, and
`getAttribute("class")` in test filenames, with no default class exemptions.
`no-mistakes-disable-*` directives require a non-empty `-- <reason>`. See
[the rule reference](eslint-rules/test-no-style-class-assertion.md).

### `test-no-typed-enqueue-fake`

Opt-in. `singleExportPattern?: string` matches the imported export name (or
literal indexed access key) with a regular expression. `moduleGlobs?: string[]`
selects import specifiers and narrows the export pattern when both are
configured (an unbound `typeof` name has no module and matches the pattern
alone); for indexed access types it follows same-file declarations and falls
back to key matching when the property cannot be followed to one module in this
file. The rule reports Vitest and Jest mock constructors and mock wrapper types
(`Mock<...>` and `MockedFunction<...>`) that copy the type of a matching
import, including `typeof` on a namespace member, indexed access types (directly
or inside `NonNullable`), inline import types, and `Parameters<...>`. For
`vi.mocked` and `jest.mocked`, it reports only calls that install behavior
(including `const`-saved and chained calls), leaving `.mock`, `mockClear`,
`mockReset`, `mockRestore`, and bare casts alone.
`unanalyzable?: "finding" | "ignore"` defaults to `"finding"`.
See [the rule reference](eslint-rules/test-no-typed-enqueue-fake.md).

### `test-no-unfailable-assertion`

Opt-in and type-aware. ESLint offers `throwing-query` edits as suggestions.
Both `eslint --fix` and `oxlint --fix` leave the assertion unchanged.
`severities?: Partial<Record<TestNoUnfailableAssertionCode, "error" | "advisory" | "off">>`
configures per-code severity for `defined-by-type`, `same-value`,
`truthy-by-type`, `non-negative-bound`, `render-container-in-document`,
`null-returning-query`, `throwing-query`, `unanalyzable`, `discarded-locator`,
and `defined-then-deref`. `report?: "all" | "error" | "advisory"` defaults to
`"all"` and filters reported findings by configured severity.
`expectSources?: string[]` lists extra module specifiers (exact, as written in
the import) whose named `expect` export counts as the framework `expect`, so a
shared test helper that re-exports it gets definite findings. Import aliases
and local shadowing are honored, other helpers stay untrusted, and no other
file is read. `same-value` also reports repeated indexed reads that share a
stable `const` key (`row[key]`), identical side-effect-free comparisons
(`count > 0`), templates and unary expressions over constant primitives, and
`await name` on both sides.
`jestDomSetup?: boolean` explicitly declares matcher registration for the
`throwing-query` suggestion, including suites that use composed test config (and
is required to suggest changing variable-bound assertions to `.toBeInTheDocument()` when
config auto-detection cannot find `jest-dom`).
Type-based codes (`defined-by-type`, `truthy-by-type`, `discarded-locator`)
skip cleanly when TypeScript parser services are unavailable, while syntax- and
binding-based codes still run. Oxlint does not expose TypeScript parser
services to JS plugins even with `--type-aware`, so the rule writes a
once-per-run `stderr` notice under Oxlint while any type-based code remains
enabled (set those three codes to `"off"` in `severities` to silence it, and
run typed ESLint with `parserOptions.projectService` to enforce them). Disable
comments require a non-empty `-- <reason>`. See
[the rule reference](eslint-rules/test-no-unfailable-assertion.md).

### `test-no-wall-time-assertions`

Opt-in. `allowedPaths?: string[]` defaults to `[]` and exempts benchmark paths
using globs relative to the ESLint working directory. Numeric bounds on elapsed
`Date.now()` or `performance.now()` values are reported in test filenames;
files that call Vitest or Jest fake timers are exempt.
`unanalyzable?: "finding" | "ignore"` defaults to `"finding"`. See
[the rule reference](eslint-rules/test-no-wall-time-assertions.md).

### `ts-no-const-aliases`

`unanalyzable?: "finding" | "ignore"` defaults to `"finding"`. Differently
named `const` aliases and value import-equals aliases are reported, except a
`const` copy of a same-file variable or parameter that is written again after
its declaration. A qualified or `require()` import-equals is unanalyzable
instead of a silent pass. See
[the rule reference](eslint-rules/ts-no-const-aliases.md).

### `ts-no-export-renaming`

`allowDefaultReExports?: boolean` (default `false`),
`includePathPatterns?: string[]`, and
`unanalyzable?: "finding" | "ignore"` (default `"finding"`). `export import`
and CommonJS `exports.Name` / `module.exports.Name` assignments are renames
when the names differ. A right-hand side that is not one identifier is
unanalyzable instead of a silent pass. See
[the rule reference](eslint-rules/ts-no-export-renaming.md).

### `ts-preserve-null-option-defaults`

`includePathPatterns?: string[]`, `excludePathPatterns?: string[]`,
`optionObjectNames?: string[]`, and `optionObjectNamePatterns?: string[]`.

## Example configuration

```js
module.exports = [
  {
    plugins: { "no-mistakes": noMistakes },
    rules: {
      "no-mistakes/playwright-consistent-attribute": [
        "error",
        { selectorAttributes: ["data-testid", "data-pw"], canonicalAttribute: "data-pw" },
      ],
      "no-mistakes/async-call-disposition": [
        "error",
        {
          targets: [{ sourceSpecifierPatterns: ["@app/jobs"], calleeNamePatterns: ["/^enqueue/"] }],
        },
      ],
      "no-mistakes/no-global-fetch-outside-helper": [
        "error",
        { checkedPathPatterns: ["web/**"], allowedPathPatterns: ["web/lib/api/**"] },
      ],
    },
  },
];
```

See the [ESLint rule index](eslint-rules/README.md) for behavior, fixes, and
suppression guidance.

Executor import matching has no module default. Set `importSpecifier` explicitly
to your database module to enable default `query`, `read`, and `write` names.
Without a module, only explicit `executorNames` select named imports; explicit
`query` also enables `.query` members. Configured modules retain member matching
with custom executor names. See the [migration notes](migrations/explicit-postgres-executors.md).

### `playwright-test-timeout-cap`

Opt-in bounded Playwright test deadline policy. Options: `max`, `fixtureMax`,
`unknownValues`, `configUnknownValues`, `registrationPackages`, `exportRoles`,
`configFiles`, `banOverrides`, and `overrideTestNames`.
With `overrideTestNames`, the ban also covers injected or locally wrapped test objects
that lack a recognizable import.
`banOverrides` defaults to false. Set it to true to report every admitted test
deadline override, including values within the cap and bare `setTimeout` or
`slow` references, including escapes through test info. `describe.configure({ timeout })`
is an override. A `timeout` on test details or a hook has no effect.
`test.configure` is not a Playwright API and is not reported. The ban does not
cover assertion timeouts, `page.waitFor*` timeouts, or `test.step` timeouts.
`test.slow()` counts because it changes the deadline; a statically false
condition does not. Project configuration timeout fields stay on the numeric cap.
The plugin exports
`PlaywrightTestTimeoutCapOptions` for TypeScript configuration.
`configUnknownValues: "defer-to-runner"` delegates only unresolved configuration
values to a separate effective runner policy; its default `"inherit"` keeps
`unknownValues` behavior. Known invalid values and checks outside configuration retain their current behavior.
Reviewed helper export roles distinguish assertions from opaque registrars;
builtin SDK and known registrar identities cannot be overridden. Under finding
policy, `effectiveSlot` reports unproved inherited registration deadlines/latches,
even when subsequent local slow operations are legal. This is not canonical
cross-file owner proof. See [the rule reference](eslint-rules/playwright-test-timeout-cap.md).

### `no-vitest-sequential`

`unanalyzable?: "finding" | "ignore"` defaults to `"finding"` when a sequential
registration's Vitest binding comes from a non-static `require`. A static
`require("vitest")` and `import = require("vitest")` are runners for `test`,
`it`, and `describe`. Vitest's default import is not a runner. See
[the rule reference](eslint-rules/no-vitest-sequential.md).

### `vitest-mock-test-file-naming`

`unanalyzable?: "finding" | "ignore"` defaults to `"finding"` when a module
mock's `vi` or `jest` binding comes from a non-static `require`. See
[the rule reference](eslint-rules/vitest-mock-test-file-naming.md).

### `test-no-delayed-rejects`

`unanalyzable?: "finding" | "ignore"` defaults to `"finding"` when a
`.rejects` matcher's `expect` comes from a non-static `require`. See
[the rule reference](eslint-rules/test-no-delayed-rejects.md).

### `test-no-error-message-matching`

`unanalyzable?: "finding" | "ignore"` defaults to `"finding"` when an
assertion's `expect` comes from a non-static `require`. See
[the rule reference](eslint-rules/test-no-error-message-matching.md).

### `vitest-timeout-cap`

Enable this single-file ESLint/Oxlint rule with explicit `files` globs for
Vitest configs/projects and test files. `defaultMax` defaults to `5000` ms for
config/project `testTimeout` and `hookTimeout`; `overrideMax` defaults to
`30000` ms for test/suite/hook overrides and `vi.setConfig` timeout defaults.
With `requireReason: true` (the default), overrides above `defaultMax` require an adjacent
`// no-mistakes-timeout-reason: <specific reason>` comment. Empty and placeholder
reasons report; a reason never bypasses either cap or unknown-value policy.
Set `requireReason: false` for a staged rollout that keeps cap enforcement while
disabling only justification findings.
`configRoot` explicitly admits plain standalone configuration exports; enable it
only for actual configuration-file scopes. Both caps must be positive finite numbers. `unknownValues` defaults to
`ignore`; set `finding` to require statically recoverable timeout values. A
non-static `require` of Vitest is one of those unresolved values.
`configUnknownValues` defaults to `"inherit"`; `"defer-to-runner"` delegates only
unresolved configuration values to a separate effective runner policy without
changing known-invalid findings or those outside configuration.
Same-module constants, aliases, config callbacks with a single return,
object/array spreads and effective `mergeConfig` precedence are supported.
See [the rule reference](eslint-rules/vitest-timeout-cap.md) for limits and
`no-mistakes` file/line/next-line suppressions.

### `gh-api-argument-safety`

Set `checkStandaloneArrays: true` to check array literals starting with
`"api"` even when the launcher is unknown. This option defaults to false.
`wrappers` entries select `callee`,
`argumentPosition`, and `includesApi`; `factoryWrappers` entries select a
`factory`, `method`, `argumentPosition`, and `includesApi` on an immediate
`factory(...).method([...])` receiver; `endpointMessage` and `methodMessage`
customize diagnostics. See [the rule reference](eslint-rules/gh-api-argument-safety.md).

### `no-localhost-env-fallback`

This opt-in rule checks public origins selected by `names`. A custom `message`
can point to deployment guidance. See [why loopback defaults are risky](eslint-rules/no-localhost-env-fallback.md).

### `no-argv-main-guard`

Opt-in, scope-aware main-module guard lint. Its optional `message` customizes
entrypoint guidance; see [the rule reference](eslint-rules/no-argv-main-guard.md).

### `no-locale-less-date-format`

Opt-in locale-argument checks for formatting methods and constructors. `methods`
replaces the default `toLocaleString`, `toLocaleDateString`, and
`toLocaleTimeString` names. Selecting `toLocaleString` also covers Number and
custom-object methods. `constructors` defaults to an empty list and selects
global members such as `Intl.DateTimeFormat` for both calls and `new`
expressions. `allowUndefinedLocale` defaults to `false` and permits explicit
undefined values when enabled, while missing arguments still report.
`unknownValues` defaults to `"ignore"`; `"finding"` reports spread first
arguments, computed members on configured constructor namespaces, and dynamic
`with`/direct-`eval` scopes. It reports `unanalyzable` for an omitted locale
when a configured constructor namespace comes from an unread import or
`require()`. Supports `no-mistakes-disable-*` directives.
Use flat-config `files`/`ignores` for scope. Direct helper calls are not checked.
The plugin exports `NoLocaleLessDateFormatOptions` for TypeScript configuration.
See [the rule reference](eslint-rules/no-locale-less-date-format.md).

### `no-comment-phrases`

Opt-in comment-phrase lint. `patterns` entries set `pattern`, optional `flags`,
and an optional scoped `message`; a top-level `message` is the fallback.
`requireSuppressionReason` defaults off and, when true, requires a nonempty
reason on this rule's `no-mistakes-disable-*` directives only.
See [the rule reference](eslint-rules/no-comment-phrases.md).

### `openai-no-chat-completions`

Opt-in ban on a configured SDK package's `chat.completions` chain, off unless
`modules` names that package. `chain` defaults to `chat` then `completions`.
`message` replaces the Responses API guidance. An unresolved local receiver (such as
a parameter or dynamic expression) reports `unanalyzable`; static imports from
another file stay quiet when the current file leaves their iterable provenance
intact. Imported wrappers are outside the rule’s scope. Both
`configs.recommended` and `configs.strict` leave the rule disabled. See
[the rule reference](eslint-rules/openai-no-chat-completions.md).

### `forbidden-member-chains`

Opt-in bans for configured static member chains. Each `chains` entry sets
`path`, an optional `receiver` (`*` or a root name), optional `mode` (`"all"`,
the default, or `"mutation"` to forbid only assignments, updates, `delete`,
destructuring targets, and `Object.assign` while allowing reads), and `message`.
A `*` segment matches any receiver when leading and any single segment when in
the middle (`caches.*.delete`). A chain of only wildcards, a trailing `*`, or a
malformed `path` or `mode` is a schema error, and existing chains containing `*`
inside a segment keep their literal meaning. A `const` string or number key is
that segment. A computed key the rule cannot read is unanalyzable when it could
complete a configured path; by default, a `*` receiver reports an uncertain
match only when at least one named segment is known to match (named receivers
keep reporting any unreadable segment, and middle `*` segments do not count as
named matches). Object destructuring of the final segment matches, and a named
root ignores shadowing. File scope stays on the lint config. See
[the rule reference](eslint-rules/forbidden-member-chains.md).

### `restricted-api-usage`

An opt-in file-local import and call policy. `targets` entries select an exact
`importedNamePattern` (with an exact `source`, a `sourcePattern`, or alone for any source), an
independent lexical `callNamePattern`, or both. `reportComputedSpecifiers: true` reports `import()`
and `require()` whose specifier the file does not fully spell, and `includeTypeMembers: true` on a
target adds interface and type literal members to `propertyNamePattern`. Bare-importable Node built-ins match with or without `node:` in both
directions (`child_process` and `node:child_process`), while packages and `node:`-only modules stay
distinct. This `node:` aliasing applies to `source` only: a `sourcePattern` reads the specifier as
written. `message` supplies a local reason and safe rewrite. `includeTypeImports: true` (default
`false`) extends `importedNamePattern` and `source` checks to declaration-level and inline
type-only imports, type-only re-exports, and namespace uses in TypeScript type positions.
On a `source` or `sourcePattern` target, `allImportDeclarations` reports every static import and
`export ... from` declaration of its modules, and `includeSubpaths` also matches their
subpaths. Set `allowDynamicImports: true` on a target to permit matching `import()`
expressions, including typed mock specifiers. Static declarations, `require()`, other
targets and `reportComputedSpecifiers` keep their existing checks.
`discardedResultOnly: true` limits `callNamePattern` to calls whose result is
discarded (expression statement, `void`, non-final comma operand, awaited or not).
Imported aliases, namespace calls, and sequence callees (`(0, fn)()`) use lexical
binding identity; a namespace import stays quiet when only allowed members are accessed and reports
when a restricted member is accessed or the namespace itself is passed on or re-exported. Lexical
call patterns intentionally also match unrelated bindings with those names. Strict lexical selectors
(`referenceNamePattern`, `declarationNamePattern`, `propertyNamePattern`,
`destructureNamePattern`, `constructNamePattern` with `constructArgumentCount`) are separate opt-ins for
owners who intend the names themselves to be forbidden. `referenceNamePattern`
matches value reads, not calls or `new` (including sequence callees `(0, fn)()`),
TypeScript declaration slots, type names, or assignment
targets. Identical messages on one node collapse. Invalid expressions fail
during initialization.
See [the rule reference](eslint-rules/restricted-api-usage.md) for file scoping,
exclusions, suppression, and complete examples.

### Explicit client and lifecycle contracts

`no-consecutive-unbatched-reads` accepts `clients`, `imports` selectors with `source` and `imported`, required `readMethods`, and optional `message`. It reports adjacent direct awaited reads on the same selected client binding unless the second references a previous result. See [the rule](eslint-rules/no-consecutive-unbatched-reads.md) for the configured independence contract and static limits.

`require-top-level-registration` accepts required `registrar` (`source`, `imported`) and `callback`, plus optional `message`. Scope owner modules with lint configuration; a genuine runtime imported registrar must receive the callback in a direct module-level expression statement. See [the rule](eslint-rules/require-top-level-registration.md).

Both rules are opt-in and support ESLint and Oxlint, custom messages, and file/line/next-line suppression. Neither is enabled by a preset.

### `no-top-level-await`

An opt-in rule for module-level `await`, `for await`, and `await using`.
`allowInImportMetaMain` defaults to `true` inside a direct main-guard consequent;
set it to `false` to report those too. `message` customizes the diagnostic. See [options and examples](eslint-rules/no-top-level-await.md).

### Error fields, adjacent awaits, and pagination

- `no-object-assign-error` accepts `constructors` to add names beyond the default `*Error` convention.
- `no-sequential-independent-awaits` accepts `minRun` to set the minimum number of consecutive awaits to report. The `ignoreCallees` option keeps authorization gates separate from protected reads. Set `readCallees` to count only reads from selected imports and `handleNames` to exclude client and transaction arguments.
- `pagination-no-exact-limit-has-next` accepts `names` to replace the default pagination flag names. `bounds` replaces the default bound (`["limit"]`) with exact identifiers or static paths such as `pageSize` or `options.limit`. `rowProperties` names the result property that holds the fetched rows, so `page.rows.length` matches. `literalFetchSizes` also matches a positive integer when the fetch asks for exactly that many rows. Fetching one extra row and comparing with `>` stays allowed. `checkUnverifiedLengths` also checks named bounds in helpers without visible fetch evidence and defaults to false; an array of flag names limits it to those names. The `checkUnverifiedBindings` option can check a variable declaration or direct assignment even when the fetch is elsewhere. This adds no checks on object properties or member assignments, so a batch result can still request an empty final read. The two options are additive and both lists use names from `names`. With either option, enable `literalFetchSizes` for positive integer comparisons such as `rows.length === 100`. Include `"getEffectiveLimit()"` in `bounds` to match direct calls such as `getEffectiveLimit(options) == rows.length` when the fetch is external. Arguments can vary. Keep batch readers that intentionally allow an empty read outside this override.

### `restricted-member-reads`

List property names in `members`. Each `allowCalls` entry requires an exact `file` relative to the linter working directory, `member`, module `source`, original `imported` name and literal `value`. Set `local` to require the exact local import name on the call or constructor. Set `constant` to require a specific top-level const identifier for the argument or option. Inline values, aliases and shadowing declarations cannot substitute for that binding. Both constraints are optional. Strings may use substitution-free templates. Without `option`, call the import directly with that literal or a const holding it. With `option`, call with no arguments on a const constructed via new with one object argument. The last effective option must match. An unknown later spread prevents the exception. A const options object must have no getters. Earlier runtime uses must be object spreads, since other uses could change its properties. Optional calls and extracted methods never qualify. Set `message` to customize the diagnostic. See [examples](eslint-rules/restricted-member-reads.md).

### `restricted-factory-usage`

Each entry in `targets` matches one exact module `source`, exported `factories` (including `default` for a callable default), and exact `owners` paths relative to the linter working directory. Default and namespace receivers can expose named factories. TypeScript external import assignments act as namespace imports. A spread or whole export of a `require()`, namespace import, or `await import()` result exposes the whole module. An object rest binding omits the statically named keys destructured beside it. Local tracing follows static module templates, loader aliases, exported object properties and spreads, static aliases, destructuring, possible branch writes, wrapper returns, literal containers, proxies and bound functions. It skips unresolved paths and does not inspect other files. Set `message` to customize the diagnostic. See [examples](eslint-rules/restricted-factory-usage.md).

### `restricted-jsx`

Opt-in, single-file JSX element and component prop policy; scope files with normal ESLint or Oxlint `files` and `ignores` blocks. Not enabled in `configs.recommended` or `configs.strict`. `targets` is a required non-empty array of entries, each carrying its own `message` naming the replacement. Each entry selects either a lowercase intrinsic `element` or an imported component by exported `imported` name plus an exact `source` or a `sourcePattern` (use `"default"` for default exports; named, renamed, default, namespace member `UI.Markdown`, TypeScript `import = require`, CommonJS `require`, and immutable `const` aliases are recognized, while local components that only share the name stay quiet). An entry either forbids the match unconditionally, forbids it when `attribute` equals literal `value` (`string | number | boolean | null`; unreadable values and attributes followed by a spread count as no match), or enforces `requiredProp` (reporting omitted props and props set to `undefined` or `void 0`). When `requiredProp` is `"children"`, non-empty nested JSX content (text other than whitespace that spans lines, an element, a fragment, a spread child, or an expression) also satisfies the prop. A spread that might supply or overwrite `requiredProp` is quiet by default; set `reportSpread: true` on the entry to report it and require the prop to be written explicitly after any spread. Invalid options fail at config load. The plugin exports `RestrictedJsxOptions` and `RestrictedJsxTarget`. See [examples](eslint-rules/restricted-jsx.md).

### `no-eager-promise-fanout`

Select declarations, variable-bound functions and methods by name in `functions`. Use lint overrides to select files. Global Promise `combinators` default to all, allSettled, any and race. Eager `methods` default to map, flatMap and forEach. Both lists replace their defaults. Immediate argument evaluation includes spreads and inline invocations. Anonymous callbacks can start their own aggregate within a serial function. Set `message` to customize the diagnostic. See [examples](eslint-rules/no-eager-promise-fanout.md).

### `nextjs-no-static-title-on-not-found-page`

Opt in on gated App Router pages with ESLint `files` globs. Public missing-item pages can otherwise match too.
`helpers` lists local import names that take a metadata object first (default empty).
`publicTitle` exempts the exact public 404 text when supplied.

### `react-no-stale-row-close`

Opt in with `setters`, an array of regular expressions matching local setter names.
Use anchors for exact names. The default empty list checks nothing.
