# `coverage-producer-assertion-owner`

## Why and when

An opt-in TS/JS project rule for configured coverage-producing callables. It
rejects the known assertion-free class: executing production code alone can
increase coverage without checking an observable result. It does **not** prove
that every covered line has adequate behavioral assertions.

## What it requires

`producers` and `assertions` must be non-empty. Producers select exactly one
prepared callable by file and symbol; missing or ambiguous selectors are errors.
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

In the [forwarded callback fixture](../../test-cases/rules/coverage-producer-assertion-owner-forwarded/fixture/boundaries.mts),
`unownedArgument` passes `unowned` to `runStep`. The helper invokes that callback,
which only awaits `Promise.resolve()`. An assertion in a different caller's
callback cannot satisfy this producer. With `unanalyzable: advise`, the check
still exits with status 1 because the callback is known and has no assertion.

An omitted or explicitly `undefined` callback can select an empty default,
which also produces a missing-owner error. Creating an object evaluates its
computed keys but leaves method bodies and parameter defaults unexecuted.
A dynamic read that may invoke an inline getter remains advisory under
`advise` because the selected property is unknown.

See the [migration examples](../../plugins/no-mistakes/skills/no-mistakes/references/rules/coverage-producer-assertion-owner.md#migrating-callbacks-and-computed-members)
for the call paths and fixes.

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

When a helper invokes a forwarded callback, a failed local import on the
callback’s export path appears in `incomplete` even if the producer also
asserts directly. This also applies when one helper forwards the callback
to another. For `run(callback, setup = callback())`, an unknown setup
argument retains the callback’s source requirement without proving execution.
A known non-undefined setup skips that requirement, including a literal
supplied through `.bind(null, callback, 1)`. When factory branches agree on
the bound argument layout, later callbacks stay traceable even if only one
branch proves a bound slot contains a literal. Passing the callback without invoking it does not require that
source for this rule.

When a forwarded callback comes from a namespace member such as `invoke(api.check)`,
whether it keeps its configured export selector (`check` on the module imported as `api`)
depends on what the exported binding resolves to:

- **Resolved callables** — an exported function or a binding that resolves directly to a
  callable keeps its configured `{ module, export }` selector.
- **Factory results** — a configured factory-built assertion (an immutable binding
  initialized from a call expression, such as `export const check = makeAssertion(verify)`)
  keeps its exported name when passed as a callback through either a named import or a
  namespace import, even when the factory's return value is opaque.
- **Unresolved conditional values and non-callables** — a configured export name alone
  does not prove that a namespace member resolves to a callable. Conditional expressions
  (`export const check = strict ? strictCheck : looseCheck`) and short-circuit expressions
  are excluded from the factory fallback, and non-callable values (such as
  `export const count = 42`) do not resolve to a callable. Passing them through a namespace
  member (see [`conditional.yml`](../../test-cases/rules/coverage-producer-assertion-owner-forwarded/callback/conditional.yml))
  drops the assertion selector and leaves the callback invocation `unresolved-dispatch`
  under `unanalyzable` instead of crediting an unproven or non-callable export.

For `function* prepare(cb, setup = cb()) { yield setup }`, both
`prepare(verify)` and `prepare(verify, undefined)` run `verify` before the
iterator advances. Ordinary helpers use the same argument test.
`prepare(verify, null)` skips the default and its source prerequisites.
An unknown argument keeps those prerequisites without proving execution.
A conditional argument inside `cb(flag ? 1 : 2)` still calls `cb`, while
`flag ? cb() : null` leaves the call uncertain. Generator bodies stay deferred.
A nested call keeps its own argument choices. For example, if an outer
default calls `inner(1)`, the first parameter of `inner` skips its default.
For a bound runner-table member, the preset arguments come before the
arguments from the dispatcher when selecting a callback default.
An eager default that calls a runner table must satisfy its member checks.
A traversal limit that prevents those checks leaves the result uncertain.
Each rule application stops at its configured assertions. A table behind
such an assertion creates no obligation for that application, even when
the traversal budget runs out before reaching the assertion.

For a bounded runner table, an empty selected group has no member obligations and
does not discard its sibling groups. Distinct callbacks and bounded runner tables
forwarded through intermediate helper chains resolve against the active producer's
entry while preserving the normal call graph and traversal limits. For an external
runner such as `spawnSync`, the rule matches the dispatching helper and the member's
import against each `ownership` contract. The configured owner must reach an assertion.
When multiple `ownership` contracts share the same `producer` and `via`, they act as
alternative owners for that dispatch on both direct calls and runner-table members:
either path passes when any matching owner reaches a configured assertion, fails when
none does, and stays `unanalyzable` when none proves an assertion and at least one is
uncertain. If one alternative drops out because a nested required-table member is
missing an assertion owner, that discarded alternative does not leave an uncertainty
cap on a producer that asserts on its own. Source failures in any matched owner still make `check` incomplete.
Distinct table members remain independently required: a contract for `spawnSync` cannot
cover an unmatched `execSync` or an unowned `execFileSync` in the same group. When one
member is definitively missing an assertion owner, that definite missing-member finding
takes precedence over `unanalyzable` even if another member is unresolved or cut off by
a traversal bound.

## When a helper dispatches a runner table

In the [saved fixture](../../test-cases/rules/coverage-producer-assertion-owner-forwarded/fixture/review-regressions.mts),
`boundedNestedTable` calls `equal(1, 1)` directly, then calls `dispatchMixed(key)`.
The direct assertion covers the producer. The rule still needs to check every
runner that `mixed[key]` can select.

With [`maxNodes: 1`](../../test-cases/rules/coverage-producer-assertion-owner-forwarded/fixture/review-regressions.yml),
the producer uses the only node, so traversal stops before it reaches the
table. The rule reports a `traversal-limit` cause. When checking this producer
alone, `unanalyzable: advise` puts an advisory in `advisories` (exit 0), while
`unanalyzable: report` puts a finding in `rules` (exit 1).

At the default traversal budget the rule reaches the table. With only
`boundedNestedTable` selected and `unanalyzable: advise`, it reports a missing
assertion owner for `review-regressions.mts#noop` and exits 1 without an
advisory. The direct `equal` call cannot establish ownership for each selectable
runner, so increasing the budget alone cannot make the producer pass.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/coverage-producer-assertion-owner.md).
