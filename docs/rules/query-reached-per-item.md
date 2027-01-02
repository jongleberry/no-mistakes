<!-- cspell:ignore hget bytearray -->
# `query-reached-per-item`

## Why and when

Enable this rule when repeated single-item queries should be replaced with a
batch helper or folded into a parent query. Parallel promises can still make
one round trip per item; transaction-client calls can execute serially even
when the caller uses `Promise.all`.

## What it catches

A local function can return a callback that only updates a private number
and computes a numeric result. Repeating that arithmetic cannot reach a
query. An unknown factory or a callback that reads another object still
needs analysis.

The report follows calls from loops and collection callbacks through helpers
to a query or other configured effect. A batch operation can serve the whole
collection in one round trip. Mapping a single-item helper across that same
collection still makes a separate request for each item, even if the caller
awaits all the promises together.

A helper can forward an executor selected by the effect configuration. The
rule carries typed, returned, or configured-target leaf evidence through exact
parameter forwarding, including when the caller's executor value is a factory
result that cannot itself be resolved. A transaction-function spelling proves
the helper body but not the caller's opaque value, so it does not forward.
Executor evidence for one configured effect family does not seed a different
family; overlapping selectors still belong to both.

For Python, a loop that appends `str(item)` to a local list stays clean.
An imported database call such as `from db import query` followed by
`query(item)` reaches the configured `db.query` target. In Go, a helper
that only formats an item with `fmt.Sprint` stays clean. A shadowed name or
a method on an unknown receiver can still need review. For an async Python
helper, the rule follows `await fetch(item)` to a query. Collecting calls to
`fetch(item)` in a list leaves execution unproven. The same applies when
collecting generators. A direct consumer such as
`sum(query(item) for item in items)` or a string's `join` runs the
generator body immediately. Direct iteration in a `for` loop, comprehension
or `yield from`, unpacking and membership tests also consume a generator.
The rule follows a single iterable passed to `min` or `max` and a generator
expression passed directly to a known list's `extend` or a set's `update`.
Passing the same generator to `append` stores it without running it.
The `source=` argument to `bytes` or `bytearray` consumes a generator too.
The two-argument form `iter(query, None)` can call `query` repeatedly when
consumed. The rule leaves this lazy callback unproven.
Sorting a known list can still run a query through its `key` callback.

Go bindings in sibling files can shadow built-ins across
the selected package, even if the rule excludes the sibling from reports.
Passing a package constant, variable or type as a call argument does not
by itself indicate a callback. A parameter or local variable that shares
a package function's name takes precedence in its scope. If the local
binding has a function type or a function literal as its initial value,
it can still be a callback. This includes a local closure with a unique
name and a local alias of a package function. `regexp.MatchReader` can
call application code through `ReadRune`, so it needs review even when
`regexp.MatchString` would be clean. Methods do not shadow
built-ins. An unreadable Go sibling may contain a package declaration
that shadows a built-in, so affected calls stay unproven.
JSON encoding can dispatch to a custom method.
Go collection operations such as `sort.Sort` can call user code through
an interface. Sorting primitive integers uses a known ordering.
A comparator such as `store.Less` passed to
`sort.Slice` still needs review when the call target is unknown. Python
`map` and `filter` defer callbacks until iteration. Advancing an iterator can resume
a generator that runs a query. Dynamic code passed to `eval` or `exec` can
also hide a query. Unproven calls follow `options.unanalyzable`.

The rule identifies ordinary built-ins and formatting functions from the
callee. It does not infer runtime methods on every argument. A query hidden
inside a custom Python `__str__` or Go `String` method can go undetected
when called implicitly by `str(item)` or `fmt.Sprint(item)`. Go calls to
`errors.Is` or `errors.As` can invoke custom `Is`, `As` or `Unwrap` methods.
The string scanning functions in `fmt` can invoke a custom `Scan` method.
The rule does not follow these implicit calls. The same limit
applies to a local list's `extend(iterator)` when the iterator comes from
elsewhere and runs a query during iteration. Sorting a list can also
invoke custom comparisons through `__lt__` without an explicit callback.
A list call such as `values.sort(**options)` stays unproven because the
mapping can supply a key callback.

A Python assignment expression in a lambda body can shadow an imported
target within that lambda. In a default argument, the assignment binds
in the enclosing scope. A use before the import in source order stays
unproven, even in a helper that might run later. When only `db.query`
is configured, `from db import lookup` followed by `lookup(item)` is clean,
just like `db.lookup(item)`. A name from another module, even one with
the same prefix such as `from db.helpers import fetch`, stays unproven
unless a target identifies that module or matches the call. The rule
matches the exported name without inspecting its implementation.

A whole-chunk read can map each row to a label. Both `row.active ? "yes" : "no"`
and an equivalent `if/else` with two direct returns preserve that relationship.
Returning the same label on both paths or reading the outer loop's indexed
row loses it. A captured mutable array can also change before a callback runs,
and two settings paths initialized from the same object can change together.
In either case the rule reports the read when it cannot prove a stable batch.

Reading a scalar from a chunk keeps the batch intact. Mutating the chunk
through an array or object alias invalidates the proof for later reads on
that path. Passing a single indexed item alongside a batch still counts.

A loop can also run a query in a destructured parameter default. For
`function load({ page = query() })`, both `load({})` and
`load({ page: undefined })` run the initializer. Supplying a page skips it.

A literal condition selects one callback arm. `false ? save : clean` is
`clean`, and an unknown condition keeps both arms. Assigning
`Promise.resolve` changes an awaited `Promise.resolve(callback)` only after
that assignment has run. A write inside a function that startup does not
call, or a write after a top-level await that an earlier sibling has already
finished, leaves that earlier initializer unchanged. When the awaited
callback is still unproven, the finding stays.

A loop can reach a query through an override on a constructed subclass or
through a direct call to a base method with `super`. A new finding can
therefore expose an existing round trip even when the loop itself is unchanged.

A capped cursor loop can require the previous page’s continuation value
before reading the next page. The optional exemption covers proven sequential
page reads in counted loops and, with `checkRecursion`, recursive calls. Queries made for individual rows on each page still count.

With `options.checkRecursion` enabled (off by default), the rule follows resolved calls across files.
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

A table of functions hides the round trip. `loaders[kind](id)` in a loop can run
any function in `loaders`, so the rule reads the table. It says that it cannot
judge the call when a member reaches a query or cannot be read, and stays quiet
when every member is known to be clean. `stores[kind].load(id)` hides it in the
same way, so the rule judges `load` of each store that it can read. The object of
a package that no effect names is not such a table: `app[method](path, run)` on a
web server or `logger[level](text)` runs the package's code, not a query of this
repository. Setting it up, as `app.locals.title = title` does, does not change that.

A helper that receives the table cannot know what it holds. A concurrency pool that
runs `tasks[index]()` is correct code, and nobody can fix a round trip at that line.
The rule therefore judges the calls that pass the table, as it does for one
callback: `withConcurrency(ids.map((id) => () => load(id)), 5)` is reported when
`load` queries, and the pool itself is not.

TypeScript and JavaScript use the shared call graph. Additional language
frontends can trace supported loop and callback forms under their configured
test roots. Those frontends match explicit effect targets, so their findings
depend on the language and target definitions in scope.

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

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/query-reached-per-item.md)
