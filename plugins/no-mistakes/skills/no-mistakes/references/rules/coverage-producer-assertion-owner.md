# `coverage-producer-assertion-owner`

## Why and when

An opt-in TS/JS project rule for configured coverage-producing callables. It
rejects the known assertion-free class: executing production code alone can
increase coverage without checking an observable result. It does **not** prove
that every covered line has adequate behavioral assertions.

## What it requires

```yaml
rules:
  - rule: coverage-producer-assertion-owner
    scope: repository
    options:
      producers: [{ file: tests/coverage.mts, symbol: produceCoverage }]
      assertions: [{ module: 'node:assert', export: strictEqual }]
      maxDepth: 64
      maxNodes: 10000
      unanalyzable: report
```

`producers` and `assertions` must be non-empty. Producers select exactly one
prepared callable by file and symbol; missing or ambiguous selectors are errors.
## Options and defaults

See the [bundled configuration reference](../docs/configuration/rules.md#coverage-producer-assertion-ownership).

There are no framework, test-location, or assertion-name defaults. Assertion
imports match resolved module/export identities, including named imports,
namespace member calls, and imported aliases. For the Node assert specifiers
`assert`, `assert/strict`, `node:assert`, and `node:assert/strict`, a
default-import member call `assert.<export>()` reaches that export, and a bare
`assert()` reaches `ok`. Those specifier strings are not aliases of each other:
configuring `node:assert` does not match an import of `node:assert/strict` or
`assert`. A locally shadowed identifier or a string containing an assertion
name does not qualify. Helpers need no local assertion when their actual call descendants own
one. Actual resolved callback invocations use the canonical call graph. Storing,
registering, or forwarding a callback without invoking it supplies no assertion
evidence; reference-only callback/member edges are excluded from this proof.
Callback inference requires a resolved actual invocation. Different incoming
callback identities which the canonical graph cannot reconcile remain
unanalyzable, even when those known callbacks individually own assertions.

## Counterexample

```ts
// tests/coverage.mts
import { strictEqual } from 'node:assert';
function execute() { return 1; }
export function produceCoverage() { execute(); }
function neverCalled() { strictEqual(1, 1); }
```

## Migrating callbacks and computed members

With `unanalyzable: advise`, distinguish a known missing owner (exit 1) from
an unresolved call (advisory, exit 0 when there are no errors). Check which
code runs for the selected producer. The saved examples under
`test-cases/rules/coverage-producer-assertion-owner-forwarded/fixture`
show how resolving callbacks at each call site changes the report.

| Configuration | Before call-site resolution | Current result |
| --- | --- | --- |
| `unowned-argument.yml` | Advisory, exit 0 | Missing owner, exit 1 |
| `callback-defaults.yml` | Three advisories, exit 0 | Two missing owners, exit 1 |
| `asserting-callback.yml` | Advisory, exit 0 | Clean, exit 0 |
| `uncalled-method.yml` | Clean, exit 0 | Missing owner, exit 1 |
| `inline-getter.yml` | Clean, exit 0 | Advisory, exit 0 |

- **Forwarded callback.** In `unowned-argument.yml`, `runStep` calls the supplied
  `unowned`, which only awaits a promise. Add a check of the result to that
  callback. An asserting callback passed by another caller cannot cover it.
- **Default callback.** In `callback-defaults.yml`, both `withDefault()` and
  `withDefault(undefined)` invoke the empty default. Both fail. Supply a
  callback that checks the result or make the default check it. The control
  in `asserting-callback.yml` passes because `withDefault(verify)` calls
  `verify`, which reaches the configured `equal` assertion.
- **Uncalled method.** In `uncalled-method.yml`, creating an object evaluates
  `[computedKey()]`. It never runs the method's parameter default or body,
  so neither call to the asserting callback counts. Call the assertion helper
  directly on the path that produces the result.
- **Possible getter read.** In `inline-getter.yml`, `[key]` may select the
  getter at key `0`. The rule reports an unresolved `<inline getter>` and
  advises. Read the value and assert on it explicitly in the producer.

Run each saved configuration from the repository root to see its exit status.

```sh
root=test-cases/rules/coverage-producer-assertion-owner-forwarded/fixture
for config in unowned-argument callback-defaults asserting-callback uncalled-method inline-getter; do
  no-mistakes check --root "$root" --config "$config.yml" --format json
  echo "$config exit $?"
done
```

## Valid example

Fix by calling an assertion-bearing owner from the producer, directly or through
resolved helpers:

```ts
// tests/coverage.mts
import { strictEqual } from 'node:assert';
import assert from 'node:assert/strict';
import * as strict from 'node:assert/strict';
import { query } from 'pg';

function execute() { return 1; }
export function produceCoverage() {
  query('select 1');
  strictEqual(execute(), 1);
}
export function defaultEqual() { assert.equal(1, 1); }
export function namespaceOk() { strict.ok(1); }
export function bareOk() { assert(1); }
```

`produceCoverage` is the configured producer. Its named `strictEqual` is the
owner, so the unmodeled `query` call does not make it unanalyzable. The same
owner is reached through a default import as `assert.<export>()` and through a
namespace import as `strict.<export>()`. A bare `assert()` selects `ok`.
Configure each module string you import; `node:assert` does not cover
`node:assert/strict`. A producer that only calls `query` stays unanalyzable.

Uncalled sibling/nested functions, assertions in other files without a call
path, literal dead conditional/logical arms and loop bodies, and calls after a sequential `return`/`throw`/`break`/`continue` do not
satisfy the producer. A helper which merely calls the producer is not reachable
in the producer's forward call direction. Branch feasibility beyond these
syntactic exclusions and semantic assertion adequacy remain outside this rule.
When the switch discriminant and every case value are supported literals, only
the matching case (or default) and its fallthrough can supply evidence; direct
or plain-block abrupt exits stop that fallthrough. Unknown switch identities retain the
canonical graph's syntactic treatment.

## Ownership contracts

For an intentionally modeled callback or cross-process dispatch, configure a
genuine ownership contract:

```yaml
# Partial: under the rule's `options`
ownership:
  - producer: { file: tests/coverage.mts, symbol: produceCoverage }
    owner: { file: tests/contract.mts, symbol: assertWorkerResult }
    via: { module: 'node:child_process', export: spawn }
```

The exact originating callable must actually invoke the configured binding.
The contract adds a canonical `assertion-owner` relationship; the owner must
still reach a configured assertion. When multiple contracts share the same
`producer` and `via`, they represent alternative owners for that dispatch on
both direct calls and runner-table members: reaching a configured assertion
through any matching owner satisfies that dispatch or table member, while
failing when none asserts and staying `unanalyzable` when none asserts and at
least one alternative is uncertain. An alternative disqualified by a missing
nested required-table member drops out without leaving an uncertainty cap on a
producer with its own assertion. Source failures in any matched owner still
make `check` incomplete, and distinct runner-table members remain independently
required. A contract or dispatch in a sibling
callable supplies no evidence. Contracts belong to their rule application and
cannot satisfy another application's producers. These are trusted declarations
of real runtime contracts; the analyzer cannot validate a process protocol.

Class construction follows the canonical constructor bridge; unused methods do
not execute merely because their class is constructed. Calling a generator evaluates parameter defaults when creating the iterator.
Assertions in its body remain deferred. This
rule does not model iterator consumption, including `.next()` and asynchronous
generators: reaching a generator uses `unanalyzable` policy, even if its import is
configured as an assertion or dispatch selector. Configured generator producers
and generator ownership targets follow the same policy.

Read or parse failures in required producer, referenced helper, or modeled owner
sources always make aggregate `check` incomplete; strict Rust checks return a
source error. Fix the failing source. `unanalyzable: ignore` and suppression
directives cannot hide these failures, even when another assertion is reached.
Independent healthy applications still run.

`maxDepth` (default 64) and `maxNodes` (default 10000, including the producer)
are positive traversal bounds. A reached bound with unexplored work is
unanalyzable. Dynamic targets, unknown alternatives, and Node `fs` callback
shapes also follow shared `unanalyzable` policy: `report`
emits a finding, `advise` emits an advisory, `ignore` explicitly omits that
uncertain result. Those results never supply assertion evidence, but they are
deferred: the rule asks whether some owner is reached, so once any owner is
reached the producer passes even when another call is dynamic, hits a bound, or
is an unmodeled external module call such as a PostgreSQL client or another
Node builtin. Recognized bounded runner tables require ownership for every
member the lookup can select, even when a separate assertion is reached.
An unresolved member or a traversal bound that leaves a reachable table
unexplored follows `unanalyzable`.
Equivalent invocations of the same callable with the same callback proof
share a node slot within a traversal. Distinct bindings use separate slots.
With no owner reached, any such uncertainty is reported with
a cause-specific `unanalyzable` message. Standard built-ins are not uncertainty
(see [Built-in calls](#built-in-calls)); external process calls need contracts.

## Uncertainty diagnostics

Human output and JSON `rules[].message` / `advisories[].message` identify each
applicable cause in deterministic order:

- Unresolved dispatch includes the call file, line, exact callee expression,
  and the reason the call is opaque. For example:
  ``unresolved dispatch at src/producer.mts:2 callee `dispatch` (callee target is unknown)``.
  Rewrite dynamic dispatch as a statically resolved call or configure a genuine
  ownership contract. External calls and unmodeled callback execution name the
  corresponding call site too; unmodeled generator bodies name their module and symbol.
- Traversal limits name the option and configured or default value, plus the
  last module and callable reached on the blocked path. For example:
  `traversal limit maxDepth=1; last module src/helper.mts#helper`.
  Inspect that path and raise the named bound when more traversal is intended.
  Both `maxDepth` and `maxNodes` are reported if both block the same step.
- Source failures remain incomplete checks, with the failing file in
  `incomplete[].file` and `source failure in <file>: <error>` in
  `incomplete[].message`. Human output carries the same file and error. Fix the
  source read or parse failure; changing traversal bounds cannot resolve it.

A message names the first five causes in sorted order (file, line, then
position; traversal limits and generators after calls) and ends with `+N more`
when others exist. JSON `rules[]` / `advisories[]` findings also carry
`causes`: up to 25 entries of `{ kind, file, line?, callee?, detail }`, where
`kind` is `unresolved-dispatch`, `traversal-limit`, or `unmodeled-generator`.
Ordinary no-owner findings omit `causes`. A custom `message` is followed by the
same text. Only sites which block the proof are listed.

A direct assertion-bearing helper also settles a producer whose result chains
cleanup: `return main().finally(gracefulShutdown)` passes when `main` reaches a
configured assertion. Cleanup callbacks selected from injected dependencies or
mutable registrations, logger and error-reporter calls, and unresolved `map` or
`flatMap` callbacks do not undo that proof. Without the assertion-bearing path,
the same unresolved calls remain unanalyzable; registering a callback alone does
not establish that an assertion executes. The cleanup regression fixture uses
executable rows and a runtime harness that observes each row callback and the
configured assertion. Its six assertion-bearing producers reach the real
assertion; its seven no-owner controls execute without one. The static snapshot
separately requires the row callbacks to remain unresolved.

A named imported shutdown function passed to `.then`, `.catch`, or `.finally`
follows the same rule. An opaque receiver might implement a custom method, so
passing an assertion-bearing function to it does not prove callback execution.
A known Promise continuation with an unresolved imported callback also stays
uncertain when no other owner is reached.

The configured producer determines the forward path. A test wrapper that calls
a script and then asserts can be a proven producer. Selecting the script itself
still reports when only that calling test asserts: the test's later assertion
is outside the script's forward call closure. Select the assertion-bearing test
callable when that is the coverage producer being checked.

A producer with multiple uncertain paths reports their causes together. A reached
assertion still passes despite dispatch or traversal uncertainty. Source failures
remain errors even when an assertion is reached. Disabling this rule retains the
same output and does not collect its uncertainty details.

## Built-in calls

Standard ECMAScript built-ins and a small set of Node modules cannot reach a
repository assertion, so calling them is neither evidence nor uncertainty.
Without this model a producer whose closure is ordinary utility code would be
reported as `unanalyzable` for every `JSON.stringify`, `items.map`, or
`join` call even though none can hide an assertion. A reached assertion already
passed regardless; the model changes only which result a producer with no
reached owner receives: the definitive no-owner finding instead of a long list of
unresolved dispatch.

- Global namespaces: `JSON`, `Math`, `Number`, `String`, `Boolean`, `BigInt`,
  `Symbol`, `Date`, `Object`, `Array`, `Promise`, `console`, `Intl`, `RegExp`,
  `Buffer`, `URL`, `performance`; plus `parseInt`, `parseFloat`, `isNaN`,
  `isFinite`, `encodeURIComponent`, `decodeURIComponent`, `structuredClone`.
- Prototype methods (`trim`, `slice`, `split`, `join`, `push`, `has`, `get`, `set`,
  `test`, `getTime`, `log`, ...) on a receiver which is provably built-in
  in the same file: a string, number, regular expression, template, or array
  literal; an object literal without a member of that name; `new` of a built-in
  constructor (`Map`, `Set`, `Date`, `RegExp`, `Promise`, `AsyncLocalStorage`,
  ...); a built-in factory such as `Array.from` or `Object.keys`; a chain of
  result-preserving methods on such a receiver (`text.trim().split(',')`); or a
  name whose every declaration is built-in, through an annotation (`string`,
  `T[]`, `Map<...>`, ...) or a `const` initializer of the kinds above, including
  an `as const` assertion on a literal array. `find` on that tuple follows its
  callback; `join` on the same receiver stays a leaf. `new Date().toISOString()`
  and a `const` or parameter binding of `new Date()` or `Date` are strings, so a
  later `replace` uses the string callback rule. A call of a same-file `async`
  function is a promise. A call of a same-file function whose return type, or
  every returned expression, is an array is an array, so `.finally` and `.map`
  on those results follow the callback. An unannotated `let` binding stays
  unresolved. A receiver whose type cannot be established also admits a
  method-name fallback for these non-callback leaves, such as
  `amount.toFixed(2)`. This fallback supplies no
  assertion evidence. Resolved repository methods are still traversed, and known
  custom or incompatible receiver types retain dispatch uncertainty. Callback-taking
  methods require the receiver proof described below.
- `AsyncLocalStorage` `getStore`, `enterWith`, `disable`, `run`, and `exit`,
  on constructed or typed instances in files which import it from `async_hooks`
  or `node:async_hooks`. The imported constructor itself is not an instance.
- Synchronous Node modules `path`, `url`, `os`, `querystring`, `buffer`, and
  `string_decoder` (with or without the `node:` prefix). Other external modules,
  such as an error reporter, remain `external call has no ownership model`.
  This includes namespace bindings followed through local default or named
  re-exports and `export * as` declarations. The receiver must resolve to the
  imported namespace; matching a package or method name alone supplies no
  provenance. Shadowed receivers remain uncertain.

Named imports through a sole plain `export * from 'ext-pkg'` source also retain
the external package/export identity, including through local star barrels.
For example, `import { work } from './barrel.mjs'; work()` reports
`external call has no ownership model` when that barrel only stars `ext-pkg`.
The fallback requires an unresolved external package specifier and a simple
named export. Explicit local exports take precedence; opaque local shadows,
competing stars, cycles, excluded resolved sources and default imports remain
unknown. Static members on the imported value use the same external-call model
as direct imports. Rewrite an ambiguous barrel to an explicit named
re-export, or add an assertion-bearing owner or genuine ownership contract.
Modeled Node I/O through a proven star still requires an assertion owner.

Calls on `this.field` use the shared
[class-field proof](queue-no-enqueue-in-transaction.md#class-field-receivers).
An annotated field with an opaque initializer, later write, or escaping use
leaves the call and any callback dispatch unproven.

A built-in that invokes a callback keeps the proof: `map`, `filter`, `forEach`,
`flatMap`, `reduce`, `some`, `every`, `find`, `findIndex`, `findLast`, `findLastIndex`, `sort`, `then`,
`catch`, `finally`, `replace` / `replaceAll` (second argument), `Array.from` (second argument), `AsyncLocalStorage.run` /
`exit`, `JSON.parse` (reviver) and `JSON.stringify` (function replacer) in the
second argument on the proven global `JSON`,
and the timers `setTimeout`, `setInterval`, and `setImmediate`. The built-in executes the callback, so an inline function or a
named function the call graph resolves at that exact argument occurrence is
traversed and can reach an assertion. This includes imported helpers, local
aliases, and callback parameters when the canonical call graph proves the
callers' arguments. For ownership callback resolution, known callable arguments
from any caller are followed even when another caller supplies an unknown value.
The callback remains unresolved when no caller supplies a resolvable function.
Ordinary call reports retain their existing parameter-agreement behavior.
Direct assertion imports passed as callbacks also count as
executed assertions. Promise continuations (`then` / `finally`) and
`AsyncLocalStorage.run` use the same resolution as array iteration. Imported
aliases of the Node `AsyncLocalStorage` constructor retain receiver provenance.
Proven `run` / `exit` calls also forward their trailing arguments into the
callback for assertion ownership. Unknown or spread arguments retain uncertainty.
Actual built-in invocations still contribute uncertainty to values passed into
the callback; an unrelated direct caller cannot prove those invocation arguments.

The receiver family must support the callback method: `new Map().then(owner)`
and `(1).map(owner)` supply no ownership evidence. Callback execution is represented
by opt-in `assertion-owner` edges; enabling the rule leaves ordinary `call` queries
and call-site reports unchanged.
Zero-length arrays execute no iteration callbacks. Sparse arrays still execute
the `find` family and `Array.from` callbacks for holes. Mutating or escaping an
array invalidates its length proof, so the zero-length skip does not apply and
the callback is followed. A callback argument that still cannot be resolved
retains dispatch uncertainty. Read-only
calls such as `join` do not invalidate a later `find` callback proof. Known empty
results from `slice` and `splice` still execute no callbacks, including on sparse arrays.
Conditional aliases share this invalidation with their source arrays. Writes or
escapes through a known callback's array parameter also invalidate length evidence;
the native receiver family remains proven. An `Array.from` result is empty only
when its input length is proven zero.

An explicit array element type also supplies context for inline callback parameters:
`rows: number[]` makes `rows.map(r => r.toFixed(1)).join(',')` ordinary built-in
work. Declared string properties retain their type through a member read, and a
global `Date.UTC(...)` result is numeric when `Date` is not shadowed. Unknown
elements and stored function elements do not acquire callable identities from an
array annotation.
Both `sort` / `toSorted` comparator parameters receive the element type.
Parameter writes invalidate that context. Proven numeric `toExponential` and
`toPrecision` calls are ordinary built-in work and still require an assertion owner.

An argument with no resolved callable identity (including an unbound parameter,
a conditional expression, a member read, or a call result) remains ``built-in callback `name` is not
statically resolved``. Pass a statically resolvable function or configure a real
ownership contract. A callback occurrence elsewhere in the producer, even one
with the same name, supplies no evidence for this argument. Chained calls retain
each invocation’s argument positions: `Promise.resolve(owner).finally(noop)`
does not execute `owner`, while `Promise.resolve().then(owner).finally(noop)`
reaches it through `then`.
Calls sharing a start offset and spelling must each have their own complete
span proof; an unproven call in that group retains dispatch uncertainty.

```ts
export function owned(items: number[]) { items.map((item) => assertItem(item)); } // reaches assertItem
export function opaque(items: number[], fn: (item: number) => void) { items.map(fn); } // unanalyzable: `fn`
```

When a repository helper invokes a callback parameter directly in its body, the rule
resolves that parameter from the argument at the incoming call. A call that
passes an unknown callback follows `unanalyzable`. Other calls to the same
helper can still prove their own assertion owners. When a helper forwards its
own parameter through one or more intermediate helpers, the rule resolves the
callback or bounded runner table supplied by the active producer's entry while
preserving the normal call graph and traversal limits. A configured producer
starts with its callback parameters unknown until a call supplies a target. A runner table
member can prove a callback supplied by its own `.bind()` arguments.
An omitted or explicitly undefined argument uses a default when its callable
target is provable for that invocation. Otherwise the callback remains unknown.
When a default directly calls a callback, an omitted or explicitly `undefined`
argument proves execution. A supplied literal such as `null` skips the default
and its source prerequisites. An unknown argument keeps those prerequisites
without proving the callback runs. Construction
executes the instance constructor. Static members named `constructor` can
contribute an owner through their own invocation.

When a helper invokes a forwarded callback, a failed local import on the
callback’s export path appears in `incomplete` even if the producer also
asserts directly. This also applies when one helper forwards the callback
to another. Passing the callback without invoking it does not require that
source for this rule.

When a forwarded callback comes from a namespace member such as `invoke(api.check)`,
whether it keeps its configured export selector (`check` on the module imported as `api`)
depends on what the exported binding resolves to:

- **Resolved callables**: an exported function or a binding that resolves directly to a
  callable keeps its configured `{ module, export }` selector.
- **Factory results**: a configured factory-built assertion (an immutable binding
  initialized from a call expression, such as `export const check = makeAssertion(verify)`)
  keeps its exported name when passed as a callback through either a named import or a
  namespace import, even when the factory's return value is opaque.
- **Unresolved conditional values and non-callables**: a configured export name alone
  does not prove that a namespace member resolves to a callable. Conditional expressions
  (`export const check = strict ? strictCheck : looseCheck`) and short-circuit expressions
  are excluded from the factory fallback, and non-callable values (such as
  `export const count = 42`) do not resolve to a callable. Passing them through a namespace
  member (for example `test-cases/rules/coverage-producer-assertion-owner-forwarded/callback/conditional.yml`)
  drops the assertion selector and leaves the callback invocation `unresolved-dispatch`
  (`callee target is unknown`) under `unanalyzable`. To satisfy the rule, export a direct
  callable or factory binding, or invoke the assertion helper directly.

A module-private `as const` object can map keys to literal arrays of
statically resolved functions. It can also reference module-private `as const`
array bindings. A `for (const runner of table[key])` loop can pass the runner
to a helper that invokes the callback parameter. The loop body must be a
single unconditional call or awaited call. Other arguments can be literals
or `runner.name`. A bound helper's preset arguments determine which parameter
receives the runner. Proof requires every member to match a configured assertion
or reach one through its own calls. Findings name members with no reachable
owner. Empty selected groups have no member obligations and do not discard
sibling groups. A definite missing-member finding takes precedence over
`unanalyzable` when another member is unresolved or cut off. Unknown targets,
escaped or exported tables or arrays, and tables with more than 32 entries
across their arrays remain unproven.

A narrow production scenario table can supply an owner through a `for...of`
loop: a local or module-private `const` literal array of at most 32 plain object rows, with the
called field naming a static import. Other row fields must contain primitive
metadata; nested objects and additional callbacks remain unproven. Local
callback aliases and factory-returned tables are also outside this projection.
The iterable expression must be a simple identifier or literal array. Expressions
with side effects, such as `(swap(table), table)`, remain unproven even when their
final value names a literal table.
The loop uses a simple `const` identifier
and invokes that row member with no arguments in an unconditional expression
or `await` expression. Plain blocks and a `try` body with a non-abrupt catch are
supported. Catch-side methods named `exit` or `abort` are excluded regardless of
receiver, including `process.exit()`, `process.abort()`, and namespace aliases:
they may terminate before a later row executes. Record the error in the catch
and validate the collected failures after the loop, or call scenarios directly.
This projects opt-in `assertion-owner` edges; ordinary call reports retain their
existing output. Catch calls accept identifier or literal arguments, such as
`errors.push(error)` or `errors.push('scenario failed')`; structured argument
expressions remain unproven. Bodies exceeding 128 statement checks also remain
unproven; split larger runners into smaller direct calls.

Other dynamic tables, escaped or mutated tables, array destructuring, empty tables or entries
never called, row shadowing or reassignment, filters, early exits, and unsupported
loop-body statements do not establish an owner through this projection. Table
contents alone never prove that an unused callback executes. Incomplete cleanup
calls still cannot undo an assertion reached through a proven scenario. A table
with both known and unresolved callbacks retains its known assertion owners;
without a known owner, unresolved rows still follow `unanalyzable`.

Stored callbacks remain dispatch even on proven built-ins. For example,
`const handler = handlers.get('check'); handler?.()` stays uncertain when
`handlers` is a `Map` of callbacks. Likewise,
`checks.forEach(check => check())` stays uncertain when `checks` is an array
of stored functions: the callback parameter `check` has no resolved callable
identity. Storing an assertion-bearing function does not prove its invocation.

## Node `fs` is modeled I/O

Calls into Node `fs` (`fs`, `node:fs`, `fs/promises`, `node:fs/promises`) are
ordinary external I/O: neither assertion evidence nor unresolved dispatch. They
are recognized through named imports, namespace imports, default imports and
their member chains (`fs.readFileSync`, `fs.promises.readFile`), and statically
followed local aliases of those bindings. An `fs` call inside a helper in
another module, and a call through an explicit re-export of a wrapper around
that call, are the same modeled I/O. An `fs` producer that reaches a
configured assertion passes; one that does not gets the usual no-owner finding.

```ts
import { readFileSync } from 'node:fs';
import { equal } from 'node:assert/strict';
export function asserted() { equal(readFileSync('result', 'utf8'), 'x'); } // passes
export function withoutAssertion() { readFileSync('result', 'utf8'); } // no-owner finding
```

Shapes outside the model stay unanalyzable unless an owner is reached elsewhere: computed members
(`fs[name](...)`), dynamic `require('node:fs')`, wrappers the call graph cannot
follow, and a live `fs` call that hands a callback to be invoked later: an
inline callback or promise continuation in the same callable
(`readFile(path).then(cb)`), or a last argument whose syntax may be callable in a callback-style
API such as `fs.readFile(path, done)`, `fs.readFile(path, flag ? first : second)`,
or `fs.readFile(path, first || second)`. Such an argument may be a callback;
its invocation is not a resolved call. For `.call` and literal-array `.apply`,
this classification uses the effective arguments after removing `thisArg` or
expanding the array. `*Sync` and promise APIs
take no callback. The model conservatively treats every other `fs` export as
potentially callback-capable rather than maintaining a callback-signature
allowlist that could omit an API. Scalars, templates without substitutions
and closed literal data containers remain modeled I/O. An object or array is
closed only when all values recursively contain literal data, with static
object keys and ordinary data properties. Literal options such as
`fs.createReadStream(path, { encoding: 'utf8' })` therefore pass when their
result is asserted. TypeScript wrappers preserve this classification.
Functions or classes anywhere inside a container, identifiers, member reads,
calls, conditional/logical expressions, dynamic templates, getters, methods,
shorthand properties, computed keys, spreads and array holes remain uncertain.
The recursive proof also stops conservatively after 16 nested expression
levels. For example, `{ cb: () => {} }` is uncertain, and passes only if another call reaches an owner.
Other modules, such as `node:os`, `node:child_process`, or a PostgreSQL client,
remain unmodeled. A reached assertion owner still passes when the producer also
calls one; with no owner, the call follows `unanalyzable`. Use an ownership
contract for process dispatch that should count as an owner. Tip: set
`unanalyzable: advise` while rolling out the rule to inspect uncertain results
without failing the check.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Suppression

Rule `include`/`exclude` and project targeting select producers. Dependency
traversal may cross those producer locations to reach actual owners. `message`
customizes diagnostics; uncertainty causes are appended to that custom message. Suppress with `no-mistakes-disable-file
coverage-producer-assertion-owner`, or `no-mistakes-disable-line` /
`no-mistakes-disable-next-line` on the reported producer declaration line.

CLI: `no-mistakes check --root . --format json`. Node: `await check({ root })`,
using the same asynchronous prepared-analysis path and findings/advisories.
`CoverageProducerAssertionOwnerOptions`, `CoverageProducerFunction`,
`CoverageAssertionImport`, and `CoverageAssertionOwnership` are exported types.

## Fix

Call an assertion-bearing owner from the producer, directly or through resolved helpers.

For `function run(cb, result = cb())`, call `run(verify)` to execute the
default. Use an unconditional body call if even `run(verify, null)` should
execute the callback.
An omitted or explicitly `undefined` argument can select a statically resolved
callback default. Invoke that parameter from the helper body to prove ownership;
an explicit replacement supplies its own callback instead.

For a bounded runner table, keep the `as const` object and any referenced
`as const` arrays module-private. Use literal callable entries, with at most 32
entries across the arrays. Iterate with `for (const runner of table[key])` and
pass `runner` to a helper that directly invokes its callback parameter. Use one
unconditional call or awaited call in the loop body. Use literals or
`runner.name` for other arguments. For bound helpers, count preset arguments
when identifying the parameter that receives the runner.

Each selectable member must call a configured assertion or reach an owner
through its own calls. For an external runner such as `spawnSync`, the rule
matches the dispatching helper and the member's import against each
`ownership` contract. Multiple contracts sharing the same `producer` and `via`
are alternatives for that member (as for direct dispatch): any one asserting
owner satisfies it, while distinct table members remain independently required.
A contract for `spawnSync` cannot cover an unmatched `execSync` or an unowned
`execFileSync` in the same group.
Use a literal key or a const binding initialized to one
when the loop always selects the same entry. A direct assertion elsewhere in
the producer cannot cover a missing member. Add an assertion-bearing call to
each listed member.
Unknown member targets and reachable tables or member proofs cut off by
`maxDepth` or `maxNodes` follow `unanalyzable`. Keep runner entries statically
resolvable and avoid escaping the table or arrays. Inspect the named callable
before raising a traversal bound.

## Related rules

`forbidden-calls` restricts configured invocations. This rule instead requires a reachable configured assertion owner for each selected coverage producer.
