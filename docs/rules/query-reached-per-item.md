<!-- cspell:ignore hget -->
# `query-reached-per-item`

## Why and when

Enable this rule when repeated single-item queries should be replaced with a
batch helper or folded into a parent query. Parallel promises can still make
one round trip per item; transaction-client calls can execute serially even
when the caller uses `Promise.all`.

## What it catches/requires

Calls inside open-ended `for`, `for...of`, `for...in`, `while`, and `do` bodies are per-item.
Callbacks to `map`, `flatMap`, `forEach`, `filter`, `some`, `every`, `reduce`, and
`find` are also per-item. Promise combiners (`all`, `allSettled`, `any`, `race`)
do not make an ordinary fixed array per-item: iteration must supply its calls.
Promises accumulated inside a loop are diagnosed at their per-item calls.

A finding identifies the construct, callee, effect kind, and deterministic
shortest resolved call path to its sink. Transaction sinks are marked separately
and recommend merging statements rather than parallelizing one client.
Unresolved dynamic targets cannot prove sink reachability and are not reported.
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
including when another arm calls a factory whose result is opaque. When no arm proves a sink,
a reachable factory arm yields an `unresolved-dispatch` advisory. A known
function in `clean || save` rules out the fallback to `save`. A binding
that can be reassigned cannot use its initializer as proof. Merely passing,
retaining, or storing a callback does not execute it. Unknown or dynamically
computed callback arguments remain unresolved. Keep callback invocation
statically visible, or call the query helper directly in the loop.

A direct call can supply an executor that a downstream helper invokes repeatedly.
The trace names each forwarding helper and gives the file and line where the
parameter is invoked inside the loop or iterator. For example, the
[forwarded executor fixture](../../test-cases/rules/query-reached-per-item/forwarded-executor/entry.mts)
reports `mixed → forward → combine → readEach → execute (entry.mts:37) → write`.
Forwarding an executor to a helper that invokes it once creates no per-item
finding on its own.

An outer
loop that calls the helper or forwards the executor still reports because each
iteration starts another page walk. This includes a resolved wrapper called
in a loop, a local closure invoked per item, and a named iterator callback.
For direct calls, a parameter default runs when the argument is omitted or
proven `undefined`. Arguments supplied through `.bind()` count before the
arguments at the call site. An unknown argument layout cannot prove a default runs.
The graph checks each resolved target separately. If an override and fallback can
receive different arguments, call the fallback directly in its own branch.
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
existing caller fingerprint unchanged. See the
[outer loops and independent callbacks fixture](../../test-cases/rules/query-reached-per-item/forwarded-executor-routes/routes.mts).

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

Imported receiver mutations remain visible through later object literals,
identifier parameters, and destructured helper arguments or defaults. Replacing
an imported method makes that method unresolved through those receivers; a
method copied before replacement and an untouched method remain proven. Static
nested receiver paths retain the same distinction, while dynamic member writes
invalidate every matching path conservatively. Destructuring acquires a method
at the helper invocation, even when its receiver object was created earlier;
copying the method into that earlier object preserves the original snapshot.

### Newly reachable calls

In the receiver-paths example, an exported subclass keeps the hierarchy open.
Both the lexical target and a known override are reachable. Only the override
reaches the write, so the repeated call now triggers a finding. A single call
outside the loop stays clean.

### Capped sequential page reads

A cursor read can depend on the previous page's continuation value. The
optional exemption distinguishes capped sequential page walks from a
query for every item. Statically finite counters are exempt independently.

### Other languages

The same repeated-call analysis covers Python, Go, Rust, Rails, PHP, Java,
Kotlin, Elixir, Dart, Swift and .NET sources in configured test roots.
Results depend on the call targets each language frontend can resolve.

## Valid example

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

## Related rules

[`forbidden-calls`](forbidden-calls.md) bans configured call paths regardless of
iteration. [`postgres-require-query-annotation`](postgres-require-query-annotation.md)
requires operation names on executed SQL.
