<!-- cspell:ignore hget -->
# `query-reached-per-item`

Flag per-item calls that transitively reach an explicitly configured effect sink.
This identifies repeated database or cache round trips hidden inside helpers,
including concurrent array callbacks whose bodies contain no literal `await`.
The rule uses prepared TypeScript/JavaScript facts and the canonical call graph.
`options.languages` also projects the same per-item facts for the shipped
language frontends named below. Omitting `languages` leaves the check
TypeScript-only.

An inherited loop follows the instance override when a local abstract class
has a single directly constructed leaf subclass and neither class is exported.
Exporting a local alias of the subclass also lets importers extend it.
A cached `read()` skips the base method's default argument and body. An override
calling `super.read()` still reaches both, including a query in the default.
For exported classes, multiple subclasses or an extra use of the base
such as passing it to a mixin, the check considers both the base implementation
and known constructed overrides. A type annotation alone does not introduce
another receiver. A class exported through a visible TypeScript namespace
keeps the hierarchy open. A static accessor cannot replace an instance method.
Both halves of a static accessor pair and their arrows use the class receiver.
In `ids.forEach(function () { this.read() }, new Reader())`, the callback
uses the supplied instance when `ids` is a known array. A custom method
named `forEach` need not use its second argument as a receiver. An arrow
nested in the callback keeps the callback’s receiver. Reading a setter-only
property does not run its setter. An update such as `super.count++` both
reads and writes. Inline array literals and named arrays supply the same
callback receiver, even when the callback accepts the array argument.
Dot and literal bracket calls on a fixed tuple have the same exemption
when the callback preserves the tuple and cannot access the source argument.
A `super` getter read, setter assignment or literal bracket call can also
enter an inherited loop.
A subclass replacing the loop contributes its override when it delegates to
the inherited loop. This also applies to a single constructed subclass and
nested callbacks such as `forEach`. A replacement that calls `read()` once
without entering the inherited loop does not make that query per-item,
even if the base implementation itself queries. A static method cannot
delegate on behalf of an instance method with the same name. A base constructor
entered through `super()` still dispatches to the instance override.
Each target of a call has its own parameter defaults,
so an omitted argument only reaches initializers on that target.

## Newly reachable calls

In the saved `test-cases/rules/query-reached-per-item/receiver-paths` case,
the exported subclass keeps the hierarchy open. The graph retains the
lexical target `Quiet.read` and adds the known override `Live.read`.
Only the override reaches `write`. In a separate loop, `super.read()` in
`Direct` starts lookup at `Source`. That edge belongs to the shared graph,
so other callers of reachability queries can also see the path to `write`.
The replacement loop in `once.mts` calls `read` only once and stays clean.

The complete JSON report for this fixture changed from exit 0 to exit 1.

Before

```json
{"advisories":[],"codebase":[],"integration":[],"queues":[],"react":[],"rules":[],"warnings":[]}
```

After

```json
{"advisories":[],"codebase":[],"integration":[],"queues":[],"react":[],"rules":[{"file":"paths.mts","import":"this.read","line":5,"message":"per-item call reaches a configured effect sink; batch the helper, merge the lookup, or add a justified suppression: for-of `this.read` reaches `storage` via Quiet/run → Live/read → write","rule":"query-reached-per-item","target":"storage: Quiet/run → Live/read → write"},{"file":"paths.mts","import":"super.read","line":12,"message":"per-item call reaches a configured effect sink; batch the helper, merge the lookup, or add a justified suppression: for-of `super.read` reaches `storage` via Direct/run → Source/read → write","rule":"query-reached-per-item","target":"storage: Direct/run → Source/read → write"}],"warnings":[]}
```

## Why and when

Enable this rule when repeated single-item queries should be replaced with a
batch helper or folded into a parent query. Parallel promises can still make
one round trip per item; transaction-client calls can execute serially even
when the caller uses `Promise.all`.

## What it catches/requires

A local function can return a callback that only updates a private number
and computes a numeric result. Repeating that arithmetic cannot reach a
query. An unknown factory or a callback that reads another object still
needs analysis.

Calls inside open-ended `for`, `for...of`, `for...in`, `while`, and `do` bodies are per-item.
Callbacks to `map`, `flatMap`, `forEach`, `filter`, `some`, `every`, `reduce`, and
`find` are also per-item. Promise combiners (`all`, `allSettled`, `any`, `race`)
do not make an ordinary fixed array per-item: iteration must supply its calls.
Promises accumulated inside a loop are diagnosed at their per-item calls.

A finding identifies the construct, callee, effect kind, and deterministic
shortest resolved call path to its sink. Transaction sinks are marked separately
and recommend merging statements rather than parallelizing one client.
A call whose function a key picks at run time, such as `loaders[kind](id)`, is
reported through [`options.unanalyzable`](#tables-indexed-at-run-time). Other
unresolved dynamic targets cannot prove sink reachability and are not reported.
The shared graph follows visible function-valued methods on `const` object
literals and closed `const` arrays of literal stage objects, including named
imports of exported arrays. Rows may contain several literal function properties.
Calls assigned to `const` results, such as `const result = await stage.run(...)`,
retain the same reachability. Read-only result guards followed by an early
return also preserve the calls before and after the guard, including a checkpoint
helper receiving ordinary identifier or literal arguments before that return.
Conditions that call or mutate values, branches that fall through, stage/source
arguments, and return expressions with calls or mutations prevent this proof. For example,
`for (const stage of STAGES) await stage.run(query, id, size)` reaches queries
inside the literal `run` functions, including calls through their executor
parameters. Stage calls accept identifier, primitive literal, member-access
(`candidate.id`), and template-literal arguments built from them, but not object
literals or calls;
passing the stage or its source array elsewhere, mutating or escaping the
array in its exporter or any analyzed importer, using `this` in any row method,
or mixing unresolved methods prevents
this proof. Rewrite dynamic registries as closed literal stages with explicit
executor arguments.

Imported stage tables share one import-escape index per analysis. Distinct
exported tables reuse that proof, while namespace exposure, unresolved export
stars, and escapes through any analyzed importer retain the same conservative
reachability limits. The index is built only when an eligible imported table
needs the proof and is discarded after the analysis.

Arrow and function arguments also retain reachability when the resolved helper
invokes the corresponding parameter, such as
`both(() => query(sqlA), () => query(sqlB))` where `both(a, b)` calls `a()` and
`b()`. When a helper invokes a callback parameter inside a loop or array iterator
(directly or through another forwarding helper such as `runOuter(rows, fn)`
calling `runBatch(rows, fn)`), each caller's callback argument is resolved
independently—even when multiple callers pass different callbacks to the same
helper—and findings report at the call site where an effect-reaching callback is
passed rather than inside the shared helper body. The rule follows the known
callback arms of a conditional passed inline or through a `const` binding,
including when another arm calls a factory whose result is opaque. A literal
condition keeps only the live arm (`false ? save : clean` is `clean`); an
unknown condition keeps both. When no arm proves a sink,
a reachable factory arm yields an `unresolved-dispatch` advisory. A global
`Promise.resolve` write applies to an awaited `Promise.resolve(callback)` only
after module evaluation has run that write. A write inside a function that
startup does not call, or a write after a top-level await that an earlier
sibling has already finished, does not change that earlier initializer. An
awaited callback that is still unproven stays a finding. A known
function in `clean || save` rules out the fallback to `save`. A binding
that can be reassigned cannot use its initializer as proof. Merely passing, retaining, or storing a callback does not execute it. Known
literal tuples and immutable, unescaped local tuples passed via a spread (such
as `run(...[write])`, `run(...args)`, or an empty spread `run(...[])` falling
back to a parameter default) resolve the expanded slot; callbacks preceding a
spread resolve directly. Unknown, mutated, or `.call(...)` spreads covering a
callback slot produce an `unresolved-dispatch` advisory instead of passing
silently. Keep callback invocation statically visible, or call the query helper
directly in the loop.

A direct call can supply an executor that a downstream helper invokes repeatedly.
The trace names each forwarding helper and gives the file and line where the
parameter is invoked inside the loop or iterator. For example, the
forwarded executor fixture
reports `mixed → forward → combine → readEach → execute (entry.mts:37) → write`.
Forwarding an executor to a helper that invokes it once creates no per-item
finding on its own.

The leaf invocation may be selected by a typed executor, a returned
executor, or a configured target. Exact parameter forwarding preserves that
evidence when the caller's value is a factory result or another opaque
expression. A transaction-function spelling proves the helper body but not the
caller's opaque value, so it does not forward. Executor evidence for one
configured effect family does not seed a different family; overlapping
selectors still belong to both.

When a page query is intentional, a justified `no-mistakes-disable-line` or
`no-mistakes-disable-next-line` on the repeated invocation also covers callers
that forward the executor to that invocation. A file directive there works
the same way. A caller directive takes precedence when both apply. An outer
loop that calls the helper or forwards the executor still reports because each
iteration starts another page walk. This includes a resolved wrapper called
in a loop, a local closure invoked per item, and a named iterator callback.
For direct calls, a parameter default runs when the argument is omitted or
proven `undefined`. Arguments supplied through `.bind()` count before the
arguments at the call site. An unknown argument layout cannot prove a default runs.
The graph checks each resolved target separately, preserving each branch's own
bound prefix and argument layout across nullish or fallback choices without
leaking proofs across sibling targets.
A custom `map` method that directly invokes its first parameter inherits
repetition from a loop around the method call. Returning the callback alone
does not run it. A synchronous generator runs when its result is spread into
an array, while creating the iterator alone leaves its body suspended.
With `exemptCappedCursorPageReads: true`, a proven capped cursor page loop
does not count as an independent outer loop, so the inner directive still
applies. Suppress at the caller when the justification applies only there.

A call can produce several findings. Two loops invoking the same parameter
produce two traces. When calls on one line would produce identical messages,
the findings and suppression reasons include occurrence numbers. If one
callback reaches a sink and another has an unresolved
target, the caller gets both the finding and an advisory. This can add entries
to an advisory baseline. Moving the invocation within the helper leaves the
existing caller fingerprint unchanged.

A callback call inside a helper keeps the same exemptions as any other call:
with `exemptCappedCursorPageReads: true`, a proven capped cursor page loop that
calls `fn(token)` reports neither inside the helper nor at its callers. A helper
parameter spelled like a configured sink function (for example a `query`
parameter with `functions: [query]`) keeps its finding inside the helper body
instead of moving to callers, because callers report only callbacks that visibly
reach a sink and cannot account for an unresolved argument. Saved fixtures:
`capped-page-helper-callbacks` and `param-callee-reported-at-callers`.

With a configured `query` sink, both the loop calls and the shared per-item
helper call sites below report:

```ts
const stages = [{ run: () => query('SELECT a') }];
for (const stage of stages) await stage.run();

async function both(a: () => Promise<unknown>, b: () => Promise<unknown>) {
  await a();
  await b();
}
for (const id of ids) await both(() => query('SELECT a'), () => query('SELECT b'));

async function runBatch(items: string[], fn: (id: string) => Promise<void>) {
  await Promise.all(items.map((id) => fn(id)));
}
// Clean caller: does not reach an effect sink
await runBatch(ids, (id) => log(id));
// Flagged caller: reports here with trace runDirty → runBatch → fn (file:line) → anonymous → query
await runBatch(ids, (id) => query('UPDATE items SET seen = true WHERE id = $1', [id]));
```

This callback is only stored, so the loop call does not report:

```ts
const callbacks: (() => Promise<unknown>)[] = [];
function store(callback: () => Promise<unknown>) { callbacks.push(callback); }
for (const id of ids) store(() => query('SELECT a'));
```

To fix a per-item callback call site, pass a batch helper or replace the callback
iteration with a single bulk query before `runBatch`. For an intentional
per-item callback call, suppress at the call site with a reason:

```ts
// no-mistakes-disable-next-line query-reached-per-item -- bounded batch repair
await runBatch(ids, (id) => query('UPDATE items SET seen = true WHERE id = $1', [id]));
```

Batch the queries behind the invoked stage or helper before applying it to the
complete input, or use the rule's justified suppression for intentional calls.

Imported receiver mutations remain visible through later object literals,
identifier parameters, and destructured helper arguments or defaults. Replacing
an imported method makes that method unresolved through those receivers; a
method copied before replacement and an untouched method remain proven. Static
nested receiver paths retain the same distinction, while dynamic member writes
invalidate every matching path conservatively. Destructuring acquires a method
at the helper invocation, even when its receiver object was created earlier;
copying the method into that earlier object preserves the original snapshot.

## Options and defaults

The rule is opt-in. Configure effect families under top-level `effects` and
select them with the rule's `options.effects`; no database conventions or sink
names are inferred. Unknown effect kinds are configuration errors.

```yaml
effects:
  postgres:
    targets:
      - { module: '@data-stores/psql', export: read, category: query }
      - { module: '@data-stores/psql', export: write, category: query }
    returnedExecutors:
      - { module: "@vendor/database", export: "beginTransaction" }
    typedExecutors:
      - { module: "@vendor/database", export: "TransactionQuery" }
    returnedMembers:
      - { module: "@vendor/database", export: "writePool.connect", member: "query" }
    transactionFunctions: [tx.query]
    batchFunctions: [readMany]
  valkey:
    targets:
      - { module: '@vendor/cache', export: valkey.hget, category: cache }
rules:
  - rule: query-reached-per-item
    scope: repository
    options:
      effects: [postgres, valkey]
      allow: []
```

| Option | Default | Behavior |
| --- | --- | --- |
| `effects` | Empty | Required non-empty list of configured effect family names. |
| `allow` | Empty | Existing callsites to exempt by repository-relative `file`, optional `function`, optional `callee`, and optional one-based `line`. All supplied selectors must match. |
| `exemptCappedCursorPageReads` | `false` | Exempt proven sequential page reads in counted cursor loops and, with `checkRecursion`, recursion. |
| `checkRecursion` | `false` | Report recursion that repeats a configured effect sink. Once-only retries stay quiet. Uncertain paths follow `unanalyzable`. |
| `languages` | Empty | Shipped frontends that also project per-item call-policy facts. TypeScript stays on when this is omitted. Each name needs its configured `tests` root. |

### Recursive queries (`options.checkRecursion`)

With `checkRecursion` enabled, the rule follows resolved calls across files.
Exclusions can break a cycle. A path filter limits where findings appear.
If a cycle in scope can call a file that failed to parse, the check reports
the source failure even when the file is outside the filter. Partial checks
also mark the affected caller as incomplete.

A parse failure can also hide the return call that would complete a cycle.
When an in-scope function reaches a configured query and calls into a
failed source, that call follows `options.unanalyzable` even if the graph
shows no cycle. An unused import or a caller without a query stays quiet.
For a single self-call it also recognizes these cases.

- A top-level `if` without an `else` returns from the function itself. The
  recursive call is inside that arm and every sink comes later, or the sinks
  are in returning arms before the call. A callback's return cannot end the
  enclosing function.
- One plain `if` tests an unchanged parameter as `p`, `!p`, `p === literal`
  or `p !== literal`. The call in the true arm passes a boolean, finite
  number, string or null literal that makes the test false on re-entry.
  For example, `if (!done) return visit(true)` retries at most once.
- With `exemptCappedCursorPageReads`, the body has four statements. A counter
  comparison returns at the cap, a single `const` awaits the only sink with
  the cursor, `if (!result.next) return` checks the next cursor, and a direct
  tail call forwards that same member. The counter moves toward a numeric
  literal or an unchanged limit parameter by a positive literal step.

An ordinary recursion finding requires proof that both the cycle and a query
run on every pass. Each call in the cycle and each helper on the way to the
query must have a known owner and one resolved target. The same test applies
to the query itself. Each must run unconditionally, except that a direct
self-call can re-enable its own plain parameter test.

Only resolved direct calls inside the repository can prove a starting value.
A default parameter value counts only when one of those calls omits the
argument. An exported function that nothing in the repository calls has an
unknown starting value, even with a default.
Passing the function to another call or a JSX prop, storing it in an object
or array, assigning it to another binding, or calling it from a file that
failed to parse leaves the starting value unknown. These cases follow
`options.unanalyzable` even if a direct call passes a literal. A re-export
alone does not count as a use.

For a direct tail call that steps an unchanged counter by a positive integer
literal, the rule checks the guard at entry and after one step. For example,
after an unconditional query, `if (depth === 0) return` followed by
`return visit(depth - 1)` repeats with `visit(3)`. Both `visit(0)` and
`visit(1)` stay quiet because they make at most one self-call. With no known
starting depth, the same body follows `options.unanalyzable`. A retry that
starts at zero and increments under `attempt < 1` stops after one retry.

A conditional shortcut cannot hide an unconditional route to the same
query. The finding shows the shortest proven route, even under `ignore`.

For example, `if (first) await read(); await visit(false)` is uncertain. The
call to `visit` repeats, but the query is guarded. A conditional expression,
short-circuit operator, optional call, loop, switch, try/catch, logical
assignment or default in a parameter or destructuring pattern also prevents
proof. A labelled break can skip later calls in its block. Calling a generator
creates an iterator without running the body, and defining a class does
not run instance field initializers. These uncertain paths follow
`options.unanalyzable`. A loop can still produce a separate per-item finding. Writes in
parameter initializers and loop targets invalidate the literal retry proof.

For example, if `a()` reads and calls `b(false)`, and `b(flag)` calls `a()`
only when `flag` is true, both calls are uncertain. Removing the guard makes
both calls reportable. A call with two possible cycle targets stays uncertain.
A nested arrow or function expression bound to a variable has its own retry
parameters. An inline callback keeps the enclosing owner.
Uncertain cases follow `options.unanalyzable`. These include opposite branches,
nested guards, compound conditions, property tests, reassigned parameters,
const references, omitted retry arguments and retries that might enable a
different call. The rule never infers a retry value from object properties.
Choose how to handle uncertainty with `options.unanalyzable` (`report`, `advise` with `unresolved-dispatch`, or
`ignore`). Batch repeated work or use a justified `allow` entry.

Effect `targets` match resolved module/export bindings, including aliased
imports, namespace members, static lexical aliases, and named callbacks. The
rule selects every target in a selected family, regardless of its category.
For example, `import { valkey as cache } from '@vendor/cache'` followed by
`items.map(item => cache.hget(item))` matches `valkey.hget`; a local parameter
named `cache` does not. Calls such as `console.write()` and stream methods do
not match a PostgreSQL target. Transitive helper paths use the same selectors. Visible factory returns and
client parameter/default values, including static object and array parameter patterns, retain their bindings, including qualified
named-client command lists. Unknown or conflicting
client arguments stay unresolved. A configured cursor runner is an effect sink
per invocation; its internal batch size does not exempt an outer loop.

`typedExecutors` selects calls through parameters whose explicit callable type
resolves to the configured imported type export. Explicit named and local type
barrels preserve namespace members such as `Namespace.Query`, including renamed
imports; unrelated local types and different module names remain unselected.
Workspace package type barrels retain both their public module/export selector
and the underlying type origin, so configured package aliases remain selectable.
An unannotated parameter of a function written directly as a property of an
annotated `const` array or object literal inherits the parameter type from the
same-file alias's function-typed property (`const STAGES: readonly Stage[] = [{
run: (query) => query(sql) }]` with `type Stage = { run: (query: Query) => ... }`),
by position, so its `query(...)` call is selected even when other callers pass an
untyped value. Aliases with type parameters, imported or non-literal property
types, computed keys, defaulted parameters, and functions that are not literal
properties do not contribute a type.
Each imported stage invocation keeps its own caller location and callee in the
report, including when several stages share the same executor annotation.
Worker count does not change which invocations report. The saved
`stage-import-index-workload` fixture locks all 48 `stage.run` and `stage.check`
locations, their callback targets, and their configured executor provenance.
File filters select per-item occurrences. Their call paths can reach configured
sinks through helpers in other files.
If the selected files contain no per-item candidates, the rule skips the sink
scan. With `--verbose-timings`, `query_reached_per_item.sink_sites` records zero
for that application. The mixed benchmark workload
exercises this projection alongside other prepared checks.
Static indexed property types, including `NonNullable<Options['query']>`, preserve
the selected callable origin. Statically invoked async callbacks preserve returned
executor metadata. A nullish choice between a typed executor and a configured
export is selected only when every alternative belongs to the effect family.
`returnedMembers` selects an exact member call on the receiver returned by the configured imported factory
path. Both use binding provenance, so aliases and local variable names do not
change the match and same-spelled unrelated local methods do not match. These
selectors mark findings as transaction-client-only. They are also available to
the `effects` query, with the configured category. Its callee display uses the
configured type export for typed executors and the factory path plus returned
member for returned members (for example, `writePool.connect().query`).
Namespace-local classes, interfaces, type aliases, enums, and type parameters
shadow imported types, including declarations later in the same lexical body.
A value-only local binding does not shadow a type import. Leaving that scope
restores the imported annotation; matching still requires the configured module
and export identity.

Effect `functions` and `categories` retain the spelling matching documented for
[`effects`](../docs/cli/effects.md), including unrelated bindings with matching names.
Use targets instead of broad spelling lists to avoid those collisions. Adding
targets does not restrict existing lists. `transactionFunctions` names additional sinks
which carry the transaction marker; they require an exact source spelling and
exclude known ordinary local functions for bare names. `returnedExecutors` selects
callable factory results by import binding, regardless of local executor names. `batchFunctions` exempts paths through
configured batch/pipeline builders; another path to a sink remains reportable. Eager query calls in builder
arguments, such as `batch(items.map(item => lookup(item)))`, still report
because they execute before the builder receives their results.
See [effect configuration](../docs/configuration/effects.md).

No type, factory method, or returned member name is inferred from a database
library convention; configure exact exported type and factory/member paths.

Use exact `{file, callee, line}` entries as a reviewed rollout baseline. Omit
`line` to allow that callee throughout one file; omit `callee` to allow the file.
Remove only baseline entries reported by `unused-allow-entry`.

### Finite groups, batches, and keyset pages

The rule excludes monotone `for` loops with one `let` counter
when the initializer and bound are safe integer literals or visible `const`
numbers and the body cannot change the counter, bound, or constant step.
Increasing `<` / `<=` loops use `++` or `+= STEP`; decreasing `>` / `>=`
loops use `--` or `-= STEP`, with a positive safe integer step.
Nested open-ended loops still report their own calls; direct `eval` prevents
the counter proof. Literal `as const`
tuples and `Object.values()` over a visible enum are finite groups. An ordinary
array remains per-item, including an array initialized with literals.
`for...in` also recognizes finite enum, tuple, and closed Record keys.

`Object.entries()`, `Object.keys()`, and `Object.values()` iteration over a
`const` binding annotated as `Record<Key, Value>` is finite when `Key` is a
literal union, a visible enum, or `typeof KEYS[number]` for a literal `as const`
tuple. An object initializer with a spread can add runtime keys beyond
its annotation and remains per-item. `Record<string, Value>` and unresolved or shadowed key types remain
per-item. Container mutation, aliasing, unknown helper, constructor, or
tagged-template escapes, and callback parameters that expose the source array
prevent the exemption.

A fixed chunk loop must start at zero, compare against the input array's
`length`, and advance by a positive constant integer greater than one. Calls
can receive the matching `ids.slice(i, i + CHUNK)` batch directly or through
a local `const` inside the loop. Parentheses around the end expression,
as in `ids.slice(i, (i + CHUNK))`, preserve the match.
The input needs recognizable array
provenance, such as a parameter with an array annotation or a local type
alias for one, or a local array literal. An alias for the built-in
`ReadonlyArray<T>` or `Array<T>` may follow the function that uses it.
A `const` alias can carry this proof
from its source. A local `const` initialized with `input.toSorted(...)`
also qualifies when the input has recognizable array provenance. An
annotated parameter's default must be an array literal.
A type annotation on a
factory result gives no evidence that the factory uses the standard
`slice` method. Use a fresh array literal, such as a spread copy of the
result (`const ids = [...input]` or `let ids = [...input]`), or a justified
suppression when the runtime input is known. Use the `let` copy in the same
function before reassignment. A nested helper could run after reassignment,
so use `const` for a captured copy.
Spreading the chunk or mapping it with an inline callback that uses its
element or index parameter in the returned value preserves the batch.
Reassigning the mapper parameter to an element-derived value (such as
`id = id.trim(); return id`) preserves that proof, and a write confined to a
returning fallback branch leaves the parameter intact in the alternate branch;
an independent replacement that can reach a return still reports.
An element-dependent conditional can select distinct literal values, as in
`chunk.map(row => row.active ? 'active' : 'inactive')`. The equivalent
`if (row.active) return 'active'; else return 'inactive';` also qualifies,
including a single return inside each braced arm. Missing returns, identical arms and
indexed fallbacks such as `rows[i].active` still report.
For a short-circuit return, each possible result must satisfy the mapper proof.
Only reachable mapper results count. For example, `null ?? id` always returns `id`.
A guarded scalar literal or the global value `undefined` can serve as a fallback, while `id ?? ids[i]`
can repeat the same indexed input for every missing element and reports. A
mapper can also capture a local `const` snapshot of the chunk counter, and a
mapper-local binding can reuse the batch's name. A write to a literal array index on the input keeps a
direct slice eligible. Reassigning the input or its slice method removes that
proof. Passing the input array or a known alias to a helper inside the loop
also removes the proof because the helper can replace the method.
This includes a possible input selected from a literal such as
`({primary: ids, backup})[key]` or passed through `...[ids]`. A direct
spread `...ids` passes only the elements. A mapper parameter named `ids`
also refers to its own value, so passing that parameter preserves the proof.
Reading the input or its known alias with `ids.includes(value)` or `ids.join()`, calling a method
on an element, and mapping a fresh slice inline preserve the batch.
A local alias and array destructuring alone keep the proof, and lexical block
or `switch` shadowing of an outer alias name preserves the outer batch when only
the inner binding escapes or is written. Passing the
alias to a helper or storing it in a container loses it.
Passing `options[key]` or `{ ...options }` to a helper can expose a nested limit such as
`options.batch.limit` and invalidate the proof. Logging `options[key].limit` only reads the number.
A literal key such as `profiles["api.example"]` is one property, distinct from `profiles.api.example`.
If both paths are initialized with the same local settings object, passing
either to a helper exposes the other. Separate initializers remain distinct.
For incoming parameters the proof tracks visible paths and does not infer
sharing between siblings from unknown callers.
A fresh `let` array copy loses the exemption in a nested function, including
computed methods and function properties. A writer in another function can
run before the loop even when declared later. A later replacement in the
same function leaves the earlier direct loop exempt.
Reading `ids[i]` exposes only the element.
Storing the boolean result of `ids === original` keeps the proof. Inline predicates for `some`, `filter`, `every`,
`find` and `findIndex` may read the element and index. A callback that can
access the whole array through its third argument can change the source. Selecting
an alias from a nested or conditional array can expose the source itself.
Passing a parent of a nested clamp operand, such as `options.batch` for
`options.batch.limit`, lets a helper change the step between the slice
and the increment. Such a loop loses its batch exemption. Reading the scalar
limit with dot notation or a literal bracket key preserves it.
A mapper parameter that shadows the limit object has its own properties.
Calling a custom method on the actual limit object can change the step,
even if that method shares a name with an array method.
Passing the slice in an SQL parameter array, a substitution in an imported
`sql-template-strings` tag or its immutable alias, or a spread tuple such as
`read(...[chunk])` also counts. A module-level immutable alias declared below a
chunking function counts when the function runs after module initialization;
calls that can execute while the alias is still in its temporal dead zone still
report. A batch length or an independent array-literal
spread can accompany the batch. Calls that take a single element such as
`chunk[0]` or `ids[i]` still report, including when the element
comes from a local assignment, a destructuring write, or an enclosing
variable that carries the value across iterations. A definite scalar-literal
replacement in the variable's declaring block clears that earlier dependency.
A `var` redeclaration with a scalar initializer directly in the loop body
also clears it.
An object replacement can acquire an item again through a property write, so
the rule keeps the dependency. Queries inside a mapper or an enclosing
open-ended per-item loop also report. Calls inside a `switch` case keep
their findings because a case can be reached directly or through fallthrough.
A local batch loses its proof
after a method that may change it or after the array escapes through an earlier
call on a possible execution path, including through an object property. These
exemptions apply to queries. A configured single-job enqueue still reports
when its payload is a slice. Passing a shallow copy such as `[...chunk]` preserves the
original batch's proof. A spread of `[chunk]` still passes the batch itself.
The rule treats direct assignments to a local batch or its members anywhere in
the loop body as possible mutations, including assignments in another branch.

A runtime chunk size can use the global `Math.min(runtimeValue, CAP)`, with a
constant integer cap greater than one. A `const` can store the clamp result,
including a call operand such as `Math.min(getLimit('chunk'), CAP)`. Use the
same binding in the loop update and slice end. An inline clamp must repeat
the same stable operands in both places. Repeated calls can return different
values, so bind the clamp before the loop when one operand is a call.

The rule uses the cap as the upper bound and assumes the configured size is
meaningful and above one. An unclamped runtime size (`i += size`), a `let`
binding, `Math.max`, a cap of one or less, a shadowed `Math`, a direct write
to global `Math` anywhere in the file, or a sequence operand keep the call
reported. The rule tracks inline operands that the loop reassigns, rebinds,
or passes to another call. Writes through `globalThis` are outside its scope.

A `while (cursor)` keyset loop exempts only a direct awaited page call followed
immediately by `cursor = rows.at(-1)?.id`. The cursor must be an outer `let` /
`var` binding or parameter with one unconditional advancement. The call must
directly match a configured effect sink and receive a literal
PostgreSQL `SELECT` and `[cursor]`, with `WHERE id > $1 ORDER BY id [ASC] LIMIT N`
for a positive integer `N > 1`, and project the cursor key. Simple column
projections, table aliases, and schema-qualified tables are supported. More
complex SQL, additional cursor writes or escapes, and surrounding per-item
loops keep the call reported. Transitive helpers remain per-item because their
actual SQL may differ from the arguments supplied here. Other calls in the same
page loop still report.

With a configured `read` sink, these shapes are valid:

```ts
const MAX_PAGES = 3;
for (let page = 0; page < MAX_PAGES; page++) await read(page);

const CHUNK = 100;
for (let i = 0; i < ids.length; i += CHUNK) {
  await read('SELECT * FROM items WHERE id = ANY($1)', [ids.slice(i, i + CHUNK)]);
}

const MAX_CHUNK = 500;
const chunkSize = Math.min(getLimit('chunk'), MAX_CHUNK);
for (let i = 0; i < ids.length; i += chunkSize) {
  const chunk = ids.slice(i, i + chunkSize);
  await read(chunk.map(id => JSON.stringify(id)));
}

type Kind = 'post' | 'comment';
const grouped: Record<Kind, string[]> = groupByKind(items);
await Promise.all(Object.entries(grouped).map(([kind, batch]) => read(kind, batch)));

let cursor = initial;
while (cursor) {
  const rows = await read('SELECT id FROM items WHERE id > $1 ORDER BY id LIMIT 100', [cursor]);
  cursor = rows.at(-1)?.id;
}
```

These counterexamples still report:

```ts
for (const id of ids) await read(id);
for (let i = 0; i < ids.length; i += CHUNK) await read(ids[i]);
for (let i = 0; i < ids.length; i += size) await read(ids.slice(i, i + size)); // unclamped runtime size
const open: Record<string, string[]> = groupByKind(items);
await Promise.all(Object.entries(open).map(([kind, batch]) => read(kind, batch)));
```

Fix an individual-item query by passing the complete slice or key-group batch.
Fix an unclamped runtime chunk size with `Math.min(size, MAX_CHUNK)`, bound once in a
`const`.
Keep key spaces explicitly closed when the domain is finite. A straight-line
dependent await chain and `Promise.all([a(), b(), c()])` with distinct callees
already require no exemption; neither construct introduces iteration.

### Capped sequential page reads

Set `options.exemptCappedCursorPageReads: true` when each page read needs the
previous page's continuation value. The default is `false`; omitting the option
or explicitly setting it to `false` retains findings for runtime-bounded page loops.
Statically finite counters are excluded independently of this option.

```yaml
effects:
  postgres:
    targets:
      - { module: '@data-stores/psql', export: readPage, category: query }
rules:
  - rule: query-reached-per-item
    scope: repository
    options:
      effects: [postgres]
      exemptCappedCursorPageReads: true
```

With a configured `postgres` effect family, this page read is exempt:

```ts
let continuation = initialToken;
for (let attempt = 0; attempt < maxPages; attempt++) {
  const result = await readPage({ after: continuation });
  await handle(result.items);
  continuation = result.next;
  if (!continuation) break;
}
```

The exemption requires a counted `for` with an explicit counter comparison
against a bound, which may be non-literal. A call argument must read a variable
declared outside that loop, and the same loop body must reassign that variable
from that call's result. Names do not matter. Conditional object spreads such
as `...(continuation ? { after: continuation } : {})` count as argument reads.

The current proof accepts an increasing `let` counter with a finite numeric
initializer, `<` or `<=` against a finite numeric literal or identifier, and `++`.
The page result must be a direct awaited call assigned to one `const`, followed
by an unconditional assignment from a static property of that result. Shadowing, extra writes,
unknown spreads, result mutation or escape, and surrounding per-item contexts
keep the call reported.
The continuation must have a simple outer `let` or `var` declaration;
parameters and destructured declarations remain reported.

Only the proven page-read call is exempt. The handler still reports if it
reaches an effect; effects in the page helper's own loops still report at those
loops. `for...of`, `for...in`, callbacks, `while`, `do`, uncapped loops, offset
arithmetic, and assignments from another call remain reportable. Aliases,
destructuring, and spreads that do not prove this dependency remain reportable.

## Valid example

```yaml
# .no-mistakes.yml
effects:
  postgres:
    targets:
      - { module: '@data-stores/psql', export: read, category: query }
    batchFunctions: [readMany]
rules:
  - rule: query-reached-per-item
    scope: repository
    options:
      effects: [postgres]
```

```ts
// src/users.ts
import { read } from '@data-stores/psql';
async function readMany(ids: readonly string[]) {
  return read(ids);
}
const ids = ['alice', 'bob'];
const users = await readMany(ids);
```

The helper makes one batch call rather than one call per item.

## Counterexample

```yaml
# .no-mistakes.yml
effects:
  postgres:
    targets:
      - { module: '@data-stores/psql', export: read, category: query }
    batchFunctions: [readMany]
rules:
  - rule: query-reached-per-item
    scope: repository
    options:
      effects: [postgres]
```

```ts
// src/users.ts
import { read } from '@data-stores/psql';
async function getUser(id: string) {
  return read(id);
}
const ids = ['alice', 'bob'];
const users = await Promise.all(ids.map((id) => getUser(id)));
```

The report traces the callback's `getUser` call to the configured `read` sink.

## Fix

Use a batch twin of the helper, fold the lookup into the parent query, or add a
reviewed allow entry or suppression when ordered writes or rate limits require
the per-item behavior. For sequential paging, enable
`exemptCappedCursorPageReads` when the capped loop proves the continuation
dependency described above; otherwise use a reviewed allowance or suppression.
For transaction-client sinks, merge the statements or batch them on that client.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Other languages

`options.languages` accepts `python`, `go`, `rust`, `rails`, `php`, `java`,
`kotlin`, `elixir`, `dart`, `swift`, and `dotnet`. An unknown name fails
configuration. Each name requires a non-empty tests root:
`tests.python.packages`, `tests.go.modules`, `tests.rust.packages`,
`tests.rails.apps`, `tests.php.apps`, `tests.java.packages`,
`tests.kotlin.packages`, `tests.elixir.apps`, `tests.dart.packages`,
`tests.swift.packages`, or a non-empty `tests.dotnet.projects.*.project`.
Selected files are visible sources under that root matching the language's
source extensions, after the rule's include and exclude filters.

Python uses Ruff, Rust uses syn, and the other nine languages use Tree-sitter
grammars. The frontends extract supported loops and calls from the syntax tree,
including parenthesis-free Ruby and Elixir calls with arguments. Parse errors
produce a file-level unanalyzable result, including when a parser recovers part
of the syntax tree. Rust macro invocations are unanalyzable because their
expansions are unavailable. Inline callbacks to recognized collection
operations, such as Elixir `Enum.each` and `Enum.map`, Ruby `map`, Java
`map`, C# `Select`, and Rust `map`, are per-item positions. A finding in a
lazy adapter describes a call that can run per item if consumed. A callback
value whose body cannot be inspected, or a call whose callee cannot be
identified, follows `options.unanalyzable`. Calls outside the modeled iterator
set also follow that policy when their arguments contain an identifiable
function value. Python models callback positions in `map`, `filter`, and
`reduce`. Bare helper proof requires a unique definition in the indexed
scope. A name that could have another binding follows the unanalyzable
policy. In Elixir, Kotlin, Ruby, and Swift, helper proof treats calls in defaults
as potential calls at every invocation, including when the caller supplies an
argument. Python defaults are analyzed at definition time. A bare Ruby
identifier used as an expression in a loop or in a local helper body follows the
unanalyzable policy when the parser cannot establish a local binding, so a
helper that calls an unknown bare method is unproven rather than clean. Swift
`do { } catch { }` is not a loop; `repeat { } while` is.
All eleven languages match `effects.<family>.targets` only; `returnedExecutors`,
`typedExecutors`, `returnedMembers`, transaction markers, and batch exemptions
stay on the TypeScript path.

- **Proven**: an explicit qualified call whose normalized path (converting `::`,
  `\`, and `/` to `.`) matches a configured target `module` followed by `.` and
  `export` (including dotted exports such as `client.query`, reported as
  `enclosing → export`), or one bare local function hop whose body reaches such
  a sink (`enclosing → local → export`), with `<module>` at file scope.
- **Silent**: a qualified call on a configured target `module` whose export
  does not match a configured sink, or a bare local helper proven clean.
- **Unproven**: a member call on a receiver that is not a configured module (`item.fetch`,
  `$item->fetch`), a bare call with a possible shadowing binding, a second hop, a
  duplicate local function name, or an unreadable or unparseable file. Unproven
  calls route through `options.unanalyzable` instead of passing silently. A
  file-only `allow` entry suppresses unreadable-source findings as well as
  per-item calls in that file; selector-narrowed entries (`callee`, `function`,
  `line`) apply only to matching calls.

In Go and Python ordinary built-in calls stay clean unless a binding shadows them. Their arguments
are still checked, as are calls inside supported callbacks. A one-hop helper
containing only clean calls also stays clean.

- In Python, a direct absolute import such as `from db import query as fetch`
  lets `fetch(item)` match `{ module: db, export: query }`. The finding and
  `allow.callee` keep the spelling `fetch`. Uses before the import in source
  order stay unproven, including callback arguments. When only `db.query`
  is configured, `from db import lookup as fetch` makes `fetch(item)` clean
  just like `db.lookup(item)`. The target matches the exported name, even
  if the module internally aliases another function. A shared prefix does
  not establish a module match. For `from db.helpers import fetch`,
  configuring only `db.query` leaves `fetch(item)` unproven, including
  through a helper or a named sorting callback. A target for
  `db.helpers.fetch` proves the call. Calls on a list, dict, set or
  string literal and on a local name bound once to such a value can be
  recognized as built-in methods. A parameter named `out` alone does not
  establish that `out.append` is a list method. Class members can shadow
  imported names in the class body. Methods look up bare names outside that
  namespace. Calling an async helper constructs a coroutine, so a query
  inside the helper stays unproven unless the caller directly awaits it.
  Calling a generator helper also leaves its body deferred. A known list's
  `sort(key=query)` runs the key callback for each element, so a named
  import or lambda can still establish an effect. A keyword mapping such as
  `values.sort(**options)` can hide the key callback and stays unproven.
  Python `map` and `filter`
  construct iterators. Their callbacks stay unproven until execution can be
  established. A generator expression evaluates its outer iterable at
  construction, but defers its body. Direct synchronous consumers such as
  `sum`, `any`, `all`, `list` or a known string's `join`, and positional
  expansion such as `gather(*(query(i) for i in ids))`, run
  the body immediately. For direct generator expressions, the rule also
  follows `for` and comprehension sources, `yield from`, membership tests,
  unpacking, single iterable arguments to `min` or `max`, a known list's
  `extend`, and set and dictionary updates. Storing or returning a generator
  leaves execution unproven, as does passing it to a shadowed consumer.
  Explicit iterator advances (`next`,
  `anext`) can resume unknown generator code. These and dynamic `exec` and
  `eval` calls remain unproven. Lambda parameters and assignment
  expressions in the body can shadow imports within the lambda. Assignments
  in default arguments bind in the enclosing scope.
  Nested writes through `global` or `nonlocal` prevent a unique import
  match. A callback that yields constructs a generator, so the callback
  body stays unproven.
- In Go, import paths identify supported standard library functions, including
  aliases such as `import f "fmt"` followed by `f.Sprint(item)`. For these
  functions configure the import path in `module`. For example, match
  `f.Sprintf` with `{ module: fmt, export: Sprintf }`. The file-local alias
  `f` only supplies the spelling for reports and allowances. A function
  or variable in another visible file of the same package can shadow a
  built-in, even if the rule excludes that file from reports. A package
  constant, variable or type passed as an argument alone does not imply
  a callback. Local bindings such as parameters and range variables take
  precedence over a package function of the same name in that scope.
  A local declaration with an explicit function type or a function
  literal in a `:=` or `var` declaration can still represent a callback. A Go method named `len` does not shadow the built-in.
  When a sibling is unreadable, even if excluded from reports, ordinary
  built-in calls in the directory stay unproven because that file could
  shadow them. A test file does not shadow production code. Formatting
  and string operations stay clean. Calls through I/O packages such as
  `database/sql` and `net/http`, and higher-order calls such as
  `sort.Slice(items, store.Less)`, `strings.ContainsFunc` and `rand.Shuffle`,
  still need a configured target or follow
  `options.unanalyzable`. This includes `sort.Sort` and `heap.Init`, which
  invoke interface methods, and operations such as `slices.Collect` that
  execute iterator functions. JSON encoding and decoding can invoke custom
  methods. Calls such as `json.Marshal(value)` therefore need proof, while
  `json.Valid(data)` stays clean. Configured effect targets take priority.

These bindings do not identify implicit calls to user code through ordinary
formatting or conversion. When debugging a missing query, inspect custom
Python `__str__` or `__len__` methods and Go `String`, `Format` or `Error`
methods. For `errors.Is` and `errors.As`, inspect custom `Is`, `As` or
`Unwrap` methods. For `fmt.Sscan`, `fmt.Sscanf` and `fmt.Sscanln`,
inspect custom `Scan` methods. These implicit calls can hide queries.
For a local list's `extend(iterator)`, inspect the source of the
iterator. The rule can miss a query in a generator passed by name and
consumed implicitly. For `values.sort()`, inspect the elements' `__lt__`
methods. To make a database effect visible, call the configured target
explicitly before formatting the result.

See the saved fixtures in
`test-cases/rules/query-reached-per-item/language-call-policy/` and the unit
suite in `crates/no-mistakes-cli/tests/support/registered/query_reached_per_item_languages.rs`
(and `crates/no-mistakes-cli/tests/support/registered/query_reached_per_item_languages/`)
for the covered language syntax shapes. The `call-sites` query stays
TypeScript-only. No shipped language is declined.

### Unanalyzable inputs

In TypeScript and JavaScript, `options.unanalyzable` applies to a [table indexed at run time](#tables-indexed-at-run-time) and to uncertain recursive calls when `checkRecursion` is enabled. Setting it to `ignore` hides both kinds of uncertainty. Unproven calls in a language named by `options.languages` follow `options.unanalyzable`: `report` (the default) is a finding, `advise` is an advisory with cause kind `unresolved-dispatch`, and `ignore` drops the call. A language named in `options.languages` whose configured roots match no file with that language's extensions is reported the same way (file `<language> roots`), so a misspelled root cannot turn the policy off silently. Rust `map`, `filter`, and `inspect` closures count as per-item only when the receiver chain shows a collection (`iter()`, `into_iter()`, a range, `chars()`, and similar); `Option::map` stays once. Ruby, PHP and the other Tree-sitter frontends treat `where`/`select` arguments as callbacks only when they are closures or known function values, so `User.where(active: true)` is not a finding.

A custom rule `message` is shown before the text of proven and unproven findings.

### Tables indexed at run time

`loaders[kind](id)` in a loop can run any function in `loaders`, and the key
does not prove which one. The rule reads the table and reports the call through
`options.unanalyzable` when one member reaches a configured sink, or when a
member or the table cannot be read. It is never an ordinary finding.

- The same holds for `const load = loaders[kind]`, `let load = loaders[kind]`,
  `const { [kind]: pick } = loaders`, `ids.map(loaders[kind])`,
  `loaders[kind]?.(id)`, a nested table, an array read by index, and every arm of
  `(loaders[kind] ?? read)(id)` or a conditional.
- When a key picks an object, `stores[kind].load(id)` or
  `const store = stores[kind]`, the rule judges `load` of every store it can read.
  A method named in `functions` or `transactionFunctions` is matched by name, so
  `rows[index].save()` is reported with `functions: [save]`.
- A table that is a parameter is judged at the calls that pass it, like one
  callback. See [a table as a parameter](#a-table-as-a-parameter).
- A table cannot be read when it is a `this` field, built by a function of this
  repository, or changed after its declaration. The rule does read
  `ids.map((id) => () => load(id))`, `tasks.push(run)`, a copy such as
  `[...tasks]` or `tasks.slice()`, and the argument of `Object.freeze`,
  `Object.seal` and `Object.values`. A function that a CommonJS file of this
  repository exports, `exports.fetchOne = ..`, cannot be read either.
- A package's own object is no table: `app[route.method](path, run)` with
  `const app = express()`, or `logger[level](text)` with `const logger = pino()`.
  This covers an `import` or a `require(..)`, and what a call or `new` of it
  returns to a `const`, here or in another file of the repository, but not a
  `require` that `createRequire` made. The call is still reported
  when the package received a table with a function that reaches a sink,
  `wrap({ item: read })`, or when an effect selector names the package's module.
  It is also reported when code gives the object a member of its own,
  `app.item = run`, `app[key] = run` or `Object.assign(app, { .. })`. Setup lines
  do not count: a write below a member, `app.locals.title = title`, keeps
  `app[kind](id)` quiet, and plain data in a member, `logger.level = "debug"`,
  `= process.env.LOG_LEVEL`, `Object.assign(job, { status: "running" })`,
  `Reflect.set(job, "status", "x")`, `Object.defineProperty(job, "status", { value: "running" })`,
  `Object.defineProperties(job, { status: { value: "running" } })`, or a
  plain-data static- or dynamic-key write through a namespace import, keeps clean
  tables quiet (including when the same file both writes and picks from it).
  Storing a function below a member (`app.locals.item = run`) still reports a
  call that picks from that member (`app.locals[kind](id)`).
- A table is quiet when all its members are known and none reaches a sink.
  Local functions, exports of a package, globals and plain data are all known.
- Loops over a finite list, chunk loops and keyset pages are exempt here too.
  So are `batchFunctions`, `exemptCappedCursorPageReads` and `allow`.

To fix one, call the function by name in each branch, or move the choice out
of the loop into one batch call. Making the table a `const` object of named
functions clears an unreadable table only when none of its members reaches a
sink. For `allow`, write the printed callee label (for example
`callee: loaders[kind]`); unsupported sub-expressions such as `next++` or a call
print as `<expression>`.

#### A table as a parameter

```ts
async function withConcurrency(tasks: (() => Promise<unknown>)[], limit: number) {
  let next = 0;
  async function worker() {
    while (next < tasks.length) {
      const index = next++;
      await tasks[index]();
    }
  }
  await Promise.all(Array.from({ length: limit }, worker));
}

await withConcurrency(ids.map((id) => () => load(id)), 5); // reported when load queries
```

The helper itself is not reported. Each call that passes the table gets the answer that
a [callback argument](#what-it-catchesrequires) gets:

- An ordinary finding when a function of the table reaches a sink. It names the
  path, `withConcurrency → tasks[index] (src/pool.ts:6) → load → read`. As for a
  callback, `options.unanalyzable` does not change it.
- An `unresolved-dispatch` advisory when a call made the table or one of its
  functions, `withConcurrency(makeTasks(ids), 5)`, or a spread hides the argument.
- Nothing when all functions are clean, or when the argument is a `let`, a `this`
  field or a changed table. One function that is passed this way is quiet too.

A helper that only passes the table on is not reported either: its callers are. A
rest parameter, a destructured one, a default, a copy, `{ ...table, own }`,
`for (const plugin of plugins) plugin[hook]()`, and
`plugins.map((plugin) => plugin[hook]())` are followed in the same way. A
parameter form that cannot be followed (an object rest `{ first, ...table }`, a
destructured rest, a computed key, or an inline callback outside built-in array
iterators) and helper-owned writes (`table ??= ...`, `table.extra = ...`, or a
reaching `.push()` on a copy) route through `options.unanalyzable`. A
justified directive at `tasks[index]()` covers the callers. `allow` matches the
call that passes the table, `callee: withConcurrency`. A call in a file that the
rule does not check, such as an excluded test, is not judged.

A default that a destructured parameter has, `{ tasks = [load] }`, stands in the
helper and is judged there. A method named in `functions`, `given[kind].query(id)`,
is also reported in the helper.

These stay quiet although the function is not known:

- A `Map` lookup, `handlers.get(kind)(id)`.
- Built-in string lists in array callbacks or `for...of`, such as
  `Object.keys(x).map((name) => name[method]())`,
  `Object.getOwnPropertyNames(x).map(...)`, and `.split()`/`.match()` when the
  receiver is proven to be a string (a literal, template, `string`-typed
  binding, `String(...)`, or an unchanged `const`/string method chain on one).
  Unreadable non-string lists and `.split()`/`.match()` on untyped or unknown
  receivers still report.
- `stores[kind].load(id)` for a store that the rule cannot read, as for
  `store.load(id)`: an object that a call or `new` made, as in
  `queues[kind].add(id)`, or a parameter whose callers pass such an object. Also
  `const { load } = stores[kind]`, and `loaders[kind].call(self, id)`. This holds
  unless the method name is listed in `functions` or `transactionFunctions`
  (matched by name, so `rows[index].save()` is reported with `functions: [save]`).
- A table call inside a helper function that the loop calls, such as
  `const dispatch = (kind, id) => loaders[kind](id)` called from the loop.
- `users.find(filters[kind])` when `users` has no array type or array literal and
  the table cannot be read, because `find` can be a repository method that takes
  data. The same holds for the other array methods, except `forEach` and `flatMap`.
- A member of a package's own object, `client[method](id)`, when no effect
  selector names that module. What the package received counts only as a table
  that the rule can read: a callback alone, `app.get(path, run)`, does not.
- A function that a table member receives as an argument, `loaders[kind](read)`.
- A function that another file pushes to an imported array which already lists one.
- A `let` whose first value is a plain function that is later reassigned from a
  table (`let run = load; if (strict) run = clean[kind]; run(id)`).
- A helper function that picks from a table parameter when the helper lives as
  a property or method of an object or class (`group.arrow(table, ids, kind)`,
  `group.method(...)`, `new Runner().method(...)`).

## Suppression

Prefer a function-scoped allowance for a reviewed exception:

```yaml
# Partial: under the rule's `options`
allow:
  - file: src/tasks.ts
    function: backfillPage
    callee: query
```

`function` matches the exact enclosing caller name from the canonical call
graph, as shown at the start of the finding's call path. It must be non-empty.
It selects the per-item call being reported, rather than a helper or effect sink
later in the path. Calls in another function in the same file still report.
Callers without a name cannot match this selector. If multiple callers have
the same reported name, also supply `line` to disambiguate them.
Adding or removing lines before a named function does not change its selector.
An optional `line` further narrows the allowance to that one-based call line.
Existing file-only entries keep exempting every matching call in the file.

Use `no-mistakes-disable-next-line query-reached-per-item` or
`no-mistakes-disable-line query-reached-per-item` at the reported callsite, or
`no-mistakes-disable-file query-reached-per-item` for a justified file exception.

## Related rules

[`forbidden-calls`](forbidden-calls.md) bans configured call paths regardless of
iteration. [`postgres-require-query-annotation`](postgres-require-query-annotation.md)
requires operation names on executed SQL.

CLI: `no-mistakes check --root . --format json`. Node API: the asynchronous
`check({root, config})` and `analyzeProject()` check query expose the same rule.

Unused `allow` entries are non-failing `unused-allow-entry` advisories by default at the
configuration entry's file and line. For an existing file, the application must
actually check that file, and supporting graph facts must be usable. Entries for
existing excluded or unchecked files stay silent. Overlapping selectors that
match a finding all count as used. A function selector that matches no finding
is unused even when another function in that file has a finding. File-only
entries are also reported when unused. Remove obsolete entries or correct their
selectors; see [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail.
On upgrade, remove only entries reported by `unused-allow-entry`. Keep broad
allowances that still match individual-item findings.
`ignore` omits unused-entry diagnostics.
See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

An upgrade can also make a source suppression unused. With
`reportUnusedDisableDirectives: report`, `unused-disable-directive` fails
the check. Remove the obsolete `no-mistakes-disable-next-line query-reached-per-item`
comment above the now-exempt call. Keep directives associated with remaining
findings.

An in-scope `advisory:query-reached-per-item` baseline entry for an exempt
call can become stale and fail the check. From the repository root, run
`no-mistakes check --write-baseline --format json` with the same configuration
and analysis scope as CI to prune stale entries. Review the baseline diff
before committing it. See [check baseline ratchet](../docs/configuration/baseline-ratchet.md).

With `reportUnusedAllowEntries: report` or `advise`, `allow[].file` also
produce `unused-allow-entry` when the literal path is absent from both the
request inventory and disk, within the application's configured scope. Remove
the entry or fix its path. Existing excluded or ignored files and empty glob
matches stay silent; narrowed runs do not audit paths outside their scope.
See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

Callee-qualified entries such as `{ file: src/deleted.mts, callee: query }`
use the same missing-file proof, including when the rule excludes
`**/*.test.*`. Only matching excluded paths stay silent; the exclude list does
not disable the audit. Default and configured skipped directories are omitted
from the expected analysis scope, while explicitly reopened project roots remain
included. Missing-file proof needs complete requested file membership, not
successful parsing of unrelated files. Existing-file staleness still requires
usable graph facts; narrowed primary or graph requests stay conservative.
