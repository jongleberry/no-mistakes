# `postgres-lock-inventory`

The inventory covers SQL files selected by `sqlInclude` and lock sites in
JavaScript and TypeScript. At maximum effort it also covers Rust calls
through configured SQLx executors.

## Why and when

Use this rule to record the lock surface of selected code and review changes to
that surface over time. The baseline makes new lock sites visible for review;
it does not assert that an existing lock is safe or that a project has no locks.

A local builder can return two queries in one object. When
`const { query: q } = selectIds(n)` selects a query containing `FOR UPDATE`,
`read(q)` contributes a lock site at the SQL source. Returning a limit or a
list of values alongside the query preserves the site. A getter, computed key,
possible spread override or intervening write prevents that proof and leaves
the executor call unanalyzed.

When a loop calls one helper to append the elements of a short literal
array, the inventory can see a lock added on the last iteration. A helper
that stores the statement for later mutation leaves the query unproven.

A TypeScript parameter such as `options: QueryOptions & { signedAt?: Date }`
keeps the configured executor identity of `QueryOptions`. When both
`options.query` and the imported `write` are proven executors, a call through
`const run = options.query ?? write` contributes its locks. An unknown fallback,
a replaced query method or unreadable SQL leaves an unanalyzed entry instead.
The same applies when the configured type is intersected with `any`,
`unknown` or `never`. For example, `QueryExecutor & any` can admit an
unrelated function, so its calls cannot establish lock sites.

Strict identity checks (`===` and `!==`) do not execute SQL. A local
`let` that stores a transaction solely for such comparisons adds no gap.
Passing that local to an unknown function still leaves a gap.

For example, suppose `write` is a configured executor, `tx` is an opened
transaction and `run` calls its argument with fixed SQL. These calls illustrate
two ways to choose an executor.

```ts
await run(flag ? write : tx)
await run(after?.(tx) ?? tx)
```

Both branches of the conditional are known. The optional call keeps the
`tx` fallback visible, but an opaque `after` can itself use the transaction.
That call leaves one gap. Newly traced locks can appear in `added`, and
previously accepted gaps can become stale when `baselineUnanalyzed` is enabled.

A plain template can include a multiline SQL string returned by an imported
helper, even through a workspace barrel. For example, in
``query(`SELECT * FROM (${selection("task.id")}) r`)`` a `FOR UPDATE` in
either the outer statement or the returned query counts. A string constant
from another module also contributes its SQL when joined with `+`.

An open string pasted into the SQL can change which locks it takes. When the
reader cannot establish the text, an unanalyzed baseline entry is expected
with `baselineUnanalyzed` enabled. The same applies when a dynamic table name
or a list of conditions cannot be resolved, even if every helper is readable.

When a TypeScript helper runs SQL through a recognized executor in scope,
passing a transaction to it adds no duplicate lock or dynamic SQL gap.
If the query has no direct inventory entry (for example, an untyped parameter
or an excluded helper file), each resolved call can contribute a lock.
Helper queries use the ordinary executor SQL reader, including for tagged
templates, local statement variables, imported constants and appended SQL.
A complete exported constant fragment read inside the helper's own template,
including through a namespace member, contributes its SQL. A variable or object
whose alternatives are all provably fragments keeps that choice bounded: a lock
in any alternative counts. When one alternative is not a readable fragment, the
cautious merge applies, so unresolved SQL leaves a gap.
When a helper imports a property from a configuration object, a fragment in
a sibling property does not make a plain value unresolved. A selected fragment,
an object containing one, or a choice that may return one still needs analysis.
This includes properties reached through aliases and object spreads. When a
spread may supply an unknown fragment, the inventory reports a gap instead of
assuming the property is a bind value.

A caller can pass a fragment to a SQL helper without importing a SQL tag.
If a conditional assignment or a loop can put an imported lock in
`options.lock`, the inventory reports a gap at `query(helper(options.lock))`.
The same uncertainty follows the field through a local variable, destructuring,
a spread copy or a helper that receives the whole object. A direct read of
an unchanged `options.page` or a field written with a known number or boolean
still binds as data.

A query result starts as data. Passing a field to a call can change what a
later SQL helper receives. Here `appendLock` pushes a `FOR UPDATE` fragment
into the same array that `findMembers` binds as IDs. The inventory can no
longer prove that the array contains only data, so it records a gap in
`unanalyzed` at the query that reads it.

```ts
function appendLock(filters) { filters.push(lock) }

export async function earlier() {
  const row = await query(selectRow())
  appendLock(row.ids)
  await query(findMembers(row.ids)) // GAP
  return row.ids
}
```

Calling `row.ids.push(lock)` directly has the same effect. Even a call
below the query in a loop can run first on the previous iteration when
the row is shared across iterations. Passing `row.id` to two read-only
builders in succession leaves it analyzable.

Fixed reads and writes without locks add nothing. A transaction reaching
`query(buildStatement())` produces one gap at the query if the builder cannot
be resolved. Passing it to an opaque method such as `adapter.lock(query)`
also produces one gap. Missing or excluded helpers with unknown effects
report at the nearest in-scope call.

A transaction keeps its `.query` after a call to a configured executor or to a
helper that was read completely and does not write to or return the
transaction, so later static `tx.query(...)` calls are still read and any
`FOR UPDATE` there is listed as a lock. A helper that assigns `tx.query`,
returns the transaction, or cannot be read (including a helper taking the
transaction in a rest parameter or reading `arguments`) still leaves later
`tx.query(...)` calls unresolved.

An unrecognized use of a tracked transaction produces a gap at that use.
Examples include `let run = tx.query`, `new Repo(tx)` and `tx.execute(sql)`,
both in a helper and in the function that opens the transaction. So does passing
`tx.query` or `tx.client` to a call that cannot be followed. In the opening
function, reading or passing another property, such as `tx.id`, is quiet.
`tx.client.query(...)` in the opening function is a gap even when its SQL is
static, because the rule does not read SQL run through `tx.client`.
Truth, null, `typeof` and `in` tests, sibling option fields, returning the
handle or options, and no-argument controls such as `commit()` are quiet. The inventory
follows a transaction through options objects, object spreads and a fallback
such as `options.query ?? write` or `tx.query || write`. A value written after a
spread, as in `{ ...options, query: other }`, takes the place of the transaction only when it is
known to be another executor: a configured executor import, `null`, `undefined`, another opened
transaction, or a parameter that existed before the transaction was opened. Any other value may
be made from the same transaction. The rule then lists the lock behind the call or leaves a gap.
The same holds for a value that an object brings with it, as `last` does in
`{ ...options, ...last }`. It counts only while the object is what its `const` declared: no
property is assigned or deleted anywhere, and the object is not given to a call, such as
`Object.assign(last, extra)`, or to another name before the spread.
A gap in a copy such as `const quiet = { ...options, notify: false }` is reported once, where
the copy is made. A later spread or computed key that may replace the executor leaves a gap
too, also in `{ query: tx, ...extra }`. Passing a
transaction to a function imported from
`importSpecifier` does not by itself add a gap. The rule trusts that library
boundary and does not inspect the library's implementation. A project can
declare which argument of a library function is SQL, so the locks written there
are listed and a key or a label is never read as a statement. Queries in a
visible transaction callback still count, also when the callback joins the open
transaction: `beginTransaction({ query: tx }, async (inner) => ...)`, when the
callback is passed by name, or when it takes a destructured `{ query }`
parameter. The options object may be written at the call, built before it, or
made with a spread, as in `{ ...settings }`, in a helper and in the function
that opens the transaction. A callback passed to a configured executor factory
that cannot be read leaves a gap instead; non-opener hooks such as `onCommit`
stay quiet.

When a partially parsed SQL file contains a recovered routine or procedural
statement, the check also reports top-level locks and configured helper calls
from the statements it could read. A parse gap still marks the unreadable
part. A locking subquery in procedural control flow contributes a lock site
or a gap when its location cannot be established.

An unresolved TypeScript call keeps its key when its result type or enclosing
function name changes. Changing the SQL argument changes the key. A complete
scan reports both the displaced allowance and the new input, so reviewers can
compare them before updating the baseline.

A configured transaction wrapper that takes an executor and an inline callback
can register work without running SQL. The inventory still counts SQL inside
the callback and treats unknown forwarding helpers conservatively.

## What it catches

The inventory reports physical lock sites in the configured scope and compares
their stable keys with an optional baseline. A SQL lock-statement key includes
its root-relative file, category, token-normalized statement, and an ordinal for
duplicate identical statements in one file. SQL helper keys use the qualified
function name and duplicate ordinal.

For SQL lock statements, comment-only, whitespace-only, and line-movement
changes within a file preserve keys. LF and CRLF line endings inside ordinary
and dollar-quoted multiline string literals are treated alike. Regenerate and
review baselines fingerprinted from a CRLF checkout for statements with affected
multiline literals, since their keys change. The full statement supplies the
locking context.
A token edit anywhere in that statement, including an added lock clause, creates
replacement keys for every lock site in it. A file rename also creates new
keys. The previous keys are reported as stale. Duplicate ordinals distinguish
identical statements without using line numbers.
Configured TypeScript helper calls use the callee, argument count and static
argument shapes, plus the duplicate ordinal; changing argument values within
the same shape does not create a new helper site. SQL helper calls use only the
qualified function name and duplicate ordinal, so changes to their argument
tokens do not change the helper key.
Imported SQL sites are located at each configured executor call, so directives
at that call remain applicable. Distinct imported helper definitions in complete
alternatives retain separate sites, even when their function names match.

Counts cover the four row-lock strengths (`FOR UPDATE`, `FOR NO KEY UPDATE`,
`FOR SHARE`, and `FOR KEY SHARE`), the `NOWAIT` and `SKIP LOCKED` modifiers,
all recognized advisory-lock function prefixes, table locks, and sites found
through configured helpers. The report preserves the configured scope and
lists each unresolved SQL input separately. In selected SQL files, static locks in SQL and
PL/pgSQL functions and procedures count at their definition, including trigger
functions. A loop the parser cannot analyze leaves a gap alongside the resolved
locks. Dynamic SQL and unsupported bodies can still leave gaps. Calling a
routine does not duplicate its locks unless the call itself is a configured helper.

A query built with conditional appends can repeat a test of one unchanged value.
Where the analyzer can prove that those tests agree, it does not count the
combinations that cannot run, so such lock-free queries need no baseline entry.
It does not recognize every such test.

A query can also be composed from a function in another module, and that
function can take SQL fragments of its own, so one access condition is written
once and used by several queries. The inventory follows the call and reads the
fragments, so a `FOR SHARE` in any part of the query is listed where it is
written, and a query without one needs no baseline entry. A fragment whose text
is not known leaves a gap at the query.

A helper in the query's own file is also run at the call when its fixed SQL
would otherwise swallow a caller-supplied fragment. A conditional argument is
read as its alternatives: a lock in any readable arm counts, and an arm that
cannot be read leaves the query unresolved. A spread argument has no proven
arity, so it leaves the query unresolved. Alternatives are multiplied only at
that same-file boundary; a helper in another module keeps the unresolved
reading for a conditional call shape it would have to multiply.

A local function can replace a field that started as a number. After
`set(options, value)` writes `options.lock = value`, a query that passes
`options.lock` to a helper stays unresolved unless the replacement is proven
scalar. A literal number, a named numeric constant and an imported numeric
constant stay quiet. A write through `for (const o of [options])` also reaches
the original object. An untouched sibling such as `options.page` stays usable.

A wrapper that passes an imported value to a same-file helper can hide a
lock behind a placeholder. The inventory follows the argument into the
helper. It reads fixed SQL from project calls and reports a gap for unread
callables, unresolved local re-exports and calls that may forward a fragment.
Imported literal constants bind as data. Calls to external packages outside
the configured SQL tag module also bind as data.

A relative barrel can re-export a SQL tag under a different name. A tagged
template using that import can splice SQL into a helper argument or directly
into another template. Without a trusted tag binding, the inventory reports
a gap because the tag can change the text. An unrelated package tag keeps
its existing behavior.

A fragment assigned
through a destructuring default to an exported mutable binding is also a
fragment export, so using it fails closed instead of disappearing from the
inventory.

A helper can pick between constant texts by an option, such as one conditional
that chooses one of two `sql` templates. Every combination of the constant
choices is a form of the statement, and the inventory reads each form, so a
lock that exists in only one of them is still found. The number of forms is
bounded; a statement whose constant choices multiply past the bound stays
unresolved, but its gap says "executor SQL alternatives exceed the analysis limit"
instead of "executor SQL could not be resolved", so a bounded explosion can
be told apart from genuinely dynamic SQL.

The bound is 16 forms per helper and per expanded caller template. When two or
more helper results vary, the union across caller branches can contain
up to 64 forms. This
lets a query combine a lookup predicate, a cursor and an access filter
without losing a lock in one combination. Unknown fragments still leave
the executor unanalyzed. A frozen object record has a separate limit of 64
forms. Exceeding that limit leaves the statement unresolved with the generic
reason.

## Valid example

This configuration scopes the inventory to application and migration SQL,
recognizes the configured executor, and follows the named helper:

```ts
import { query } from "@example/db";

void query("SELECT id FROM jobs WHERE id = $1", [1]);
```

The canonical option is `baselineFile`; `baseline` names the same setting.
Both the inventory and its counts include suppressed physical sites, so adding
a suppression cannot make a new site disappear from baseline comparison.

## Counterexample

Suppose the tracked baseline contains a statement locking `jobs`, and the
configured code adds a distinct lock on `accounts`:

```ts
import { query } from "@example/db";

void query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [1]);
void query("SELECT id FROM accounts WHERE id = $1 FOR SHARE", [2]);
```

The `accounts` site is reported as added. A nearby line suppression does not
remove it from the inventory or make the baseline comparison pass.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-lock-inventory.md).

## Catalog format

The catalog keeps the default path `.no-mistakes/postgres-locks.json` so
existing configurations still find it. It uses JSON Lines despite the suffix.
The first line is `{"version":2}`. Each following line holds one resolved
site or unresolved allowance. The writer sorts both together by key and ends
the file with a newline. Independent edits can merge without changing commas
on neighboring records. Edits at the same insertion point can still conflict.

## Rust SQLx

Selected Rust SQLx files get the same inventory as TypeScript: executor lock
sites, configured helper calls and reason comments. A file the rule cannot
analyze (a parse error, SQL built at run time, missing facts) is reported as
unanalyzed by the standalone inventory and by `check` alike, so a silent skip is
never counted as a clean scan.
