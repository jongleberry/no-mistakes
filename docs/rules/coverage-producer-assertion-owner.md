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

## Explicit callbacks

In the [forwarded callback fixture](../../test-cases/rules/coverage-producer-assertion-owner-forwarded/fixture/boundaries.mts),
`unownedArgument` passes `unowned` to `runStep`. The helper invokes that callback,
which only awaits `Promise.resolve()`. An assertion in a different caller's
callback cannot satisfy this producer. With `unanalyzable: advise`, the check
still exits with status 1 because the callback is known and has no assertion.

```sh
no-mistakes check --root test-cases/rules/coverage-producer-assertion-owner-forwarded/fixture --config unowned-argument.yml --format json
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
does not discard its sibling groups. For an external runner such as `spawnSync`, the rule
matches the dispatching helper and the member's import against each
`ownership` contract. The configured owner must reach an assertion. A contract
for `spawnSync` cannot cover an unmatched `execSync` in the same group.
When one member is definitively missing an
assertion owner, that definite missing-member finding takes precedence over
`unanalyzable` even if another member is unresolved or cut off by a traversal bound.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/coverage-producer-assertion-owner.md).
