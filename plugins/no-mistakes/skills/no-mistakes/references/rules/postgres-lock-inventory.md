# `postgres-lock-inventory`

The inventory covers SQL files selected by `sqlInclude` and lock sites in
JavaScript and TypeScript. At maximum effort it also covers Rust calls
through configured SQLx executors.

Destructure the fresh result of a synchronous local builder directly, as in
`const { query: q } = selectIds(n)`. Return plain data properties with distinct
queries. A query can share the result with a limit, id or values array.
Getters, computed keys, spreads and writes before the read can leave
the executor unanalyzed.

For paged reads, keep shared SQL fragments in module-local constants and use
them only as arguments to `.append()`. Build each page on a fresh SQL tag.
Keep optional predicates and lock suffixes explicit. Check `unanalyzed` for
dynamic SQL and for paths beyond the variant limit.

In a plain template, a helper from a workspace package may return multiline
SQL. Pass a literal column such as `lookup("task.id")`. A parameter typed as
a closed union on the helper accepts that literal. An open string, or a
variable whose alternatives cannot be followed across the import, leaves an
unanalyzed entry. Keep its baseline entry with `baselineUnanalyzed` enabled.
A tag that binds a string as a parameter does not insert it as SQL. Use
`.append()` for SQL text when building a statement with that tag.

For TypeScript and JavaScript, `importSpecifier` follows named executor
re-exports by default, including renames and chains. Use the original export
name in `executorNames`. If `export *` leaves the configured origin ambiguous,
the call is unanalyzable. Re-export the name explicitly to disambiguate.

For a fixed sequence of appends, use a single call such as
`for (const part of [' WHERE active', ' FOR UPDATE']) appendPart(q, part)`.
The helper can be local or imported. Use a direct array of up to 16 literals
and a `const` loop variable. A runtime list or a helper that saves the
statement for later use can leave the SQL unproven.

## Setup

Enable `postgres-lock-inventory` only for explicitly selected executors, helper
names, and SQL files. `baselineFile` defaults to
`.no-mistakes/postgres-locks.json`; `helpers` defaults to an empty list.

Set `importSpecifier` to the transaction library. Passing a handle to its
registration hooks needs no extra factory entry. Configure the functions
that supply transaction handles in `executorFactoryNames`.

With `write` in `executorNames` and `beginTransaction` in
`executorFactoryNames`, the inventory can follow both choices below when
`run` executes fixed SQL through its argument.

```ts
let held: TransactionQuery | undefined
await using tx = await beginTransaction()
held = tx
await run(flag ? write : tx)
const chosen = after?.(tx) ?? tx
await run(chosen)
return held === tx
```

Strict comparisons (`===`, `!==`) and comparison-only `let` storage need no
allowance. Passing `held` to unknown code can expose the transaction and
still leaves a gap. The conditional has two configured executors. The
optional call preserves the `tx` fallback and leaves one gap for the opaque
callback at `after?.(tx)`.

When a previously unresolved query becomes traceable, run
`no-mistakes postgres lock-inventory` and review new locks in `added`.
Accept intentional additions manually as described below. With
`baselineUnanalyzed: true`, check `unanalyzedRemoved` for stale allowances,
then run `no-mistakes postgres lock-inventory --write-baseline` to prune them.

Result type arguments on unresolved calls no longer contribute to their keys.
For a version 2 catalog written before #8062, run the following on the
revision that produced the catalog, before editing any type arguments.

```sh
no-mistakes check
no-mistakes postgres lock-inventory --write-baseline
no-mistakes check
```

The first check recognizes the old key from the file, full executor call
(including runtime arguments and result type), and occurrence number. The
writer replaces it with the runtime key. Review and commit the catalog diff.
An extra unresolved call or changed runtime argument still blocks the write.
A removed call leaves a stale allowance that the write can drop.

Inspect the structured inventory before changing a baseline:

```sh
no-mistakes postgres lock-inventory --root . --config .no-mistakes.yml
```

The report includes category counts, stable site keys, added and removed sites,
unmarked sites when `requireReasonComment` is configured (`unmarked`),
unanalyzed SQL, grouped unresolved counts (`unanalyzedByReason` and
`unanalyzedByDirectory`), and unresolved baseline deltas (`unanalyzedAdded` and
`unanalyzedRemoved`). For SQL lock statements, comment-only, whitespace-only, and
line-movement changes within a file preserve a key; changing statement tokens,
including literals and operators, or renaming a file creates a new identity.
SQL helper keys use the qualified function name and duplicate ordinal, so
changes to helper argument tokens do not change those keys. Suppressions affect
ordinary check findings while the inventory retains physical sites.

After reviewing the initial inventory, `--write-baseline` can create a missing
baseline. Commit it. Restore a deleted tracked baseline before rewriting;
deletion cannot reset the ratchet. Subsequent writes may only prune removed
sites (and, with `baselineUnanalyzed: true`, unused unresolved allowances). To
accept an intentional addition, copy its `file`, `category`, and `key` from
`added` as a compact JSON line in key order for review. When unresolved executor
SQL prevents strict baseline creation, either narrow `include`/`exclude`/`sqlInclude`
or opt into `baselineUnanalyzed: true` to ratchet resolved sites and
fingerprint-keyed unresolved allowances. Line-only edits preserve keys.
New or grown unresolved inputs appear in `unanalyzedAdded` and fail `check`.
When the scan completes, unused allowances appear in `unanalyzedRemoved` and
fail `check` with `stale-baseline`, even when the same scan reports growth.

Set both `include` and `sqlInclude` to `["migrations/**/*.sql"]` to inventory
static locks in SQL and PL/pgSQL routine definitions. Review any remaining
procedural gaps before accepting a baseline. Omit per-rule `effort` and
uncertainty options.

Use `await postgresLockInventory({ root, config, writeBaseline: false })` for
repeated in-process inventory queries. Ordinary `check()` and
`analyzeProject({ reports: [{ type: "check" }] })` expose the rule findings.

Opt-in inventory of configured PostgreSQL lock sites. It counts lock syntax at
configured executors and configured TypeScript/SQL helper functions, including
row-lock strengths, `NOWAIT`, `SKIP LOCKED`, advisory-lock calls, and `LOCK
TABLE`. It reports configured SQL that could not be analyzed as unresolved;
unresolved SQL is never counted as lock-free.

## Why and when

Use this rule to record the lock surface of selected code and review changes to
that surface over time. The baseline makes new lock sites visible for review;
it does not assert that an existing lock is safe or that a project has no locks.

When a TypeScript helper runs SQL through a recognized executor in scope,
passing a transaction to it adds no duplicate lock or dynamic SQL gap.
If the query has no direct inventory entry (for example, an untyped parameter
or an excluded helper file), each resolved call can contribute a lock.
Helper queries use the ordinary executor SQL reader, including for tagged
templates, local statement variables, imported constants and appended SQL.
Fixed reads and writes without locks add nothing. A transaction reaching
`query(buildStatement())` produces one gap at the query if the builder cannot
be resolved. Passing it to an opaque method such as `adapter.lock(query)`
also produces one gap. Missing or excluded helpers with unknown effects
report at the nearest in-scope call.

Before reading an executor from an options parameter, a helper can call a
read-only guard such as `function check(options) { if (!options) throw new Error() }`.
Use plain parameters without defaults or rest. In an `if` test, the guard
can combine identifiers, strings, `null` and booleans with `!`, `&&`, `||`,
`??`, `===` and `!==`. Inside the guard, property reads, `typeof` and `== null` leave the
executor unresolved.

Use blocks, `if`/`else`, bare returns or throws of strings or unshadowed
built-in errors such as `new TypeError("missing")` with only string literal
arguments. A returned value or concise arrow body must be a boolean literal,
a negation or a strict comparison. Returning the options themselves could
let the caller store them.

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
static, because the rule does not read SQL run through `tx.client`. Run it with
`tx.query(...)` so the rule can read it.
In the opening function, truth, null, `typeof` and `in` tests, sibling option fields, returning the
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
To close such a gap, write the value after the spread instead of changing the
object: `{ ...options, query: other }`. A gap in a copy such as `const quiet = { ...options, notify: false }` is reported once, where
the copy is made. A later spread or computed key that may replace the executor leaves a gap
too, also in `{ query: tx, ...extra }`. Passing a
transaction to a function imported from
`importSpecifier` does not by itself add a gap. The rule trusts that library
boundary and does not inspect the library's implementation. Declare which
argument of a library function is SQL, as for
[`postgres-lock-reason`](postgres-lock-reason.md#helpers-that-take-an-executor):

```yaml
# Partial: under the rule's `options`
libraryFunctions:
  - { name: cursorRows, statementArgument: 0 }
  - { name: advisoryLock } # no argument is SQL
```

That SQL, with only the transaction and literal values beside it, is read like
executor SQL, so its locks are listed. An undeclared function is not read, and
passing it a value adds no gap. Queries in a visible transaction callback still
count, also when the callback joins the open transaction:
`beginTransaction({ query: tx }, async (inner) => ...)`, when the callback is
passed by name, or when it takes a destructured `{ query }` parameter. In that
callback, SQL that cannot be read is a gap, and a callback passed to a
configured executor factory that cannot be read leaves a gap instead; non-opener
hooks such as `onCommit` stay quiet. The options object may be written at the
call, built before it, or made with a spread, as in `{ ...settings }`, in a
helper and in the function that opens the transaction.

Some declared SQL is left out with no gap, so a missing lock site is not proof
that there is no lock. See "What is still not seen" in
[`postgres-lock-reason`](postgres-lock-reason.md#helpers-that-take-an-executor):
it lists a namespace call, another value beside the SQL, a spread there whose
properties are not all known, SQL that cannot be read in full, and SQL given by
the name of a constant in a helper.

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

For a search helper taking `words: string[]`, put a throwing guard such as
`if (words.length > 8) throw new Error("Too many words")` before
`for (const word of words)`. Append constant separators and tagged LIKE
predicates with bound words. A tagged CASE ranking expression can follow.
The inventory considers lengths zero through the numeric limit, so a limit of
15 can use all 16 forms. An earlier `if (!words.length) return ...` excludes
zero from the remaining path. An earlier `if (words.length) return ...` leaves
only zero. Larger unknown-length inputs, raw fragments and dynamic identifiers
stay unresolved. A lock in any reachable form is reported.

A query built with conditional appends is complete when the analyzer finds at
most 16 alternatives; past that the site reports "executor SQL alternatives are
incomplete". A helper can also pick between constant texts by an option: each
combination of the constant choices is one form of the statement, every form
is read, and a lock that exists in only one form is still found. When the
forms pass the bound and no form can be read at all, the gap is "executor SQL
alternatives exceed the analysis limit" rather than "executor SQL could not
be resolved" — reduce the number of independent conditional options that
multiply one statement's forms, or write the statement at the call. The bound
is 16 forms per helper and per expanded caller template. When two or
more helper results vary, the union across caller branches can contain
up to 64 forms. This
lets a query combine a lookup predicate, a cursor and an access filter
without losing a lock in one combination. Unknown fragments still leave
the executor unanalyzed. A frozen object record has a separate limit of 64
forms. Exceeding that limit leaves the statement unresolved with the generic
reason. Recognized tests that must agree count once: `p`, `!p`, `p ? a : b` and
`p && x` for a `const` or a parameter that the function never writes, and
`=== undefined`, `=== null` or `== null` comparisons of it with their negations.
A lock that needs one of these to both pass and fail cannot run and is not
listed. Each other test counts on its own, so the alternatives can outnumber the
statements that can run. That covers any test inside `with`, a property (`o.p`), a
call, a `let`, a destructured `const`, a written parameter, `eval` or `arguments` in the function, and
truth next to a comparison (`p` and `p !== undefined` differ for `""`). To
connect tests of a property, assign it to a `const` first and test that.

A helper in the query's own file can also build the query from fragments it is
given. When its fixed template cannot bind those arguments, the call is read
through the helper instead. A conditional object argument resolves when every
arm can be read; one unreadable arm and every spread argument stay unresolved.
For a helper imported from another module, a conditional object or object
variable whose alternatives are both fully readable fragment-carrying objects
is read as one correlated either/or choice. The proof survives copying the
object or destructuring a property when every alternative is a closed object
with only that property.
Alternatives that cannot be read that way merge as before and stay
unresolved when their SQL cannot be proven; spread arguments stay unresolved.
Write both alternatives readably, or write the query in the helper's module.

For a gap on `helper(options.lock)`, check local writers that receive the
object directly. Follow the assigned parameter back to the call and check
any imported constant at its export. Use a literal or a scalar constant for
data. Pass SQL explicitly to the helper so the inventory can read it.
Check direct assignments and writes through a loop over `[options]` even
when only the helper imports a SQL tag. Trace conditional and logical
assignments and local aliases back to the source. For a destructured value,
a spread copy or an entire options object, check the original object's writes.
A scalar export used directly as a page number stays a bind value.

If a gap points to `findMembers(row.ids)`, check which calls can write
a SQL fragment into `row.ids`. Include methods such as `row.ids.push(lock)`
and calls below the query in the same loop. They can affect the next pass.

If the query needs the original IDs, keep them separate from the list
that receives the fragment. Copy the array before the first write and
outside the loop. Pass the copy to the writer, or call `filters.push(lock)`
on the copy. Keep binding `row.ids` on every pass.

```ts
function appendLock(filters) { filters.push(lock) }

export async function loop(again) {
  const row = await query(selectRow())
  const filters = [...row.ids]
  while (again()) {
    await query(findMembers(row.ids))
    appendLock(filters)
  }
  return filters
}
```

`const filters = row.ids` still shares the array. If the query itself
needs the lock, put the clause in the SQL builder explicitly.

For fixed helpers with imported arguments, `input?.id` follows the same
checks as `input.id`. Computed reads such as `rows[0]` remain unresolved.
Local constructors and arbitrary methods such as `input.make()` can return
SQL. The reader assumes ordinary `trim` and `slice` behavior on plain
receivers with plain arguments. Avoid overriding those methods.

When a wrapper passes an imported fragment to a same-file helper, check the
helper argument as well as the wrapper. Fixed SQL from a project call is
read. An unread callable, unresolved local re-export or potential fragment
passed through a function leaves a gap. Prefer a direct literal export for
ordinary data. Package calls outside the configured SQL tag module stay
quiet. A tagged template from a relative barrel can also leave a gap, both
as a helper argument and inside another template. Import the configured tag
directly to make its SQL readable. A destructuring assignment default can
also give an exported mutable binding a fragment. Using that export stays
unresolved.

Inside a helper's own template, a complete exported `const` fragment is read
as SQL whether it is imported by name or through a namespace member. A mutable
export, an incomplete fragment, or a value the export cannot prove stays
unresolved rather than binding as data.

A helper imported from another module can build the query from fragments it is
given, positionally, in an array or in an object:

```ts
export function grantedSql({ ownerId, subjectId }: { ownerId: string; subjectId: SQLStatement }) {
  return sql`SELECT 1 FROM members WHERE owner_id = ${ownerId} AND subject_id = `.append(subjectId);
}

await query(
  sql`SELECT id FROM items item WHERE EXISTS (`
    .append(grantedSql({ ownerId, subjectId: sql`item.subject_id` }))
    .append(sql` FOR SHARE NOWAIT)`),
);
```

The call resolves when every fragment is a literal template. A `const` built from
them in the same function also works in an array or object, or when the call is
made inside a helper. A variable or object property that holds one of two fully
readable fragments also resolves, including a conditional object copied before
the call or destructured when every alternative is a closed object with only
the fragment property. It stays "executor SQL could not be resolved" when:

- a `const` fragment is passed on its own at the executor's own call: write the
  template there, or pass it in an object;
- a fragment is a parameter or call result, its holder's conditional or
  reassigned alternatives cannot all be read, or it is used in a loop,
  mentioned in a nested function (which may append to it), or declared in an
  outer function or the module: write the template at the call;
- the object at the executor's own call has a spread, or the variable holding it is reassigned, mutated or escaped: list the properties;
- the helper takes a rest element, a nested or array pattern, or a computed key:
  destructure one level, or take plain parameters;
- the helper appends to or returns a fragment given in an array or object, or one
  of several fragments: append the fragment to a new `sql` template instead (a
  helper may still append to and return the only `SQLStatement` passed on its own);
- the helper is called through a namespace or a variable: import it by name;
- a helper is given the same statement twice, once on its own and once in an array
  or object: pass it once;
- a value that is not known is given to a parameter whose default uses an SQL tag or
  calls anything: compute that default inside the helper's body;
- the helper calls a function only for its effect, that call cannot be followed (its
  object has a spread, for example), and the function may change SQL. It may when it
  appends, uses an SQL tag or calls anything but `console`, or when its body is not
  known: list the properties, or pass it `statement.text`;
- the query needs such a helper, and a `trustedSqlTags` tag other than
  `sql-template-strings` interpolates a value that is not known, which may be a
  fragment: keep the baseline entry;
- such a tag interpolates a fragment that a later spread may replace, as in
  ``{ filter: sql`active`, ...options }``: write the fragment after the spread, or
  choose between the two before the query;
- such a tag interpolates a name from outside the helper, as in
  `{ filter: ACTIVE, ...options }` or `[ACTIVE]`, which may be a fragment: write the
  fragment inside the helper. An imported name in an executor hole binds as a
  value unless the export is, holds or may be a fragment - a trusted tagged
  template, a call on the
  tag, an object or array holding one, a value typed as `SQLStatement`, an export
  default of one, or an alias or call of an imported name, which the scan cannot
  follow, or a mutable export assigned one even through destructuring - so a
  page size, calculation, array, enum member or boolean can stay in its own
  module.
  Only when the export is one of those fragment shapes does the query stay
  unresolved; write the fragment inside the helper then.

A call may be given the statement that a helper returned, inside a helper or beside
the query (`const s = orderById(id); log(s); await query(s);`). The call is
followed when its body can be read: a lock that it appends is listed, also when
only one branch makes the call. Global `console.*` and global `JSON.stringify(s)` (without a replacer function)
change nothing, and neither does a sync or `async` function in the repository
that only reads the statement — including calling string/array methods or chains
on `statement.text`, `statement.sql`, or `statement.values`, keeping them in
`const` locals or `{ text, values }` destructuring, `await`ing read-only calls,
`try`/`catch`/`finally` without `throw`, pure callbacks over
`statement.values`, non-builder context parameters (including optional,
object, destructured, whole-entry, and defaulted context parameters, across
all helper shapes including destructured-parameter helpers with branches), and
statement parameters typed as `SQLStatement | string`
or `{ text: string }` — or that passes only those plain values to a function or
logger of its module (`logger.debug(statement.text.trim())`). A constant or an import of
that module may be passed too, also inside an object (`format({ ...DEFAULTS, value })`). Like a literal
`sql` statement, any other call or unmodeled reference to a helper's statement —
including storing the statement in an object or array, assigning it to a
property, reading a property other than `.text`, `.sql`, or `.values`, iterating over it in a loop or
array callback, passing it to `new`, or capturing the return value of a helper
that received it — leaves the query unresolved, so PostgreSQL rules that report
unresolved SQL report the query, also when it takes no lock. This also includes
a function from a package receiving the statement itself, a method such as
`logger.info({ statement })`, `statement.strings`, an object with a property or
a spread that holds a builder, parameter defaults that reference a builder
(such as `copy = statement`), mutating module-level state (such as `queries += 1`), calling a
parameter or a method on a non-scalar parameter (`writer.flush(statement.text)`),
a `try` block with `throw`, a `JSON.stringify` replacer callback, a
mutating or builder-returning callback, and a call that appends in a callback or
in a loop that starts after the statement was made. Note that
`postgres-explain-write-rollback`, `postgres-json-relation-ids`, and any rule
with `unanalyzableSql: ignore` drop findings for queries that become unresolved.
Helpers that return a string, direct aliases, `.append(...)` on a known builder, `.text`/`.sql`/`.values` reads,
SQL template holes, and executors remain read.
Make the call beside the query and pass it `statement.text`, or make it after the
query. A helper itself is only read past such a call when the call gets plain
values, as in `log(id)`. A statement that is written beside the query itself
(``const s = sql`…`; ``) is stricter: any call that gets it, also `console.log(s)`,
leaves the query unresolved.

## Options and defaults

To keep the default executors (`query`, `read`, `write`) and add a pool,
use `extraExecutorNames: [readPool]`. To replace the defaults, use
`executorNames` instead. Choose only one. `excludeExecutorNames: [query]`
removes a name from the resulting selection. By default there are no
additions or exclusions.

`baselineFile` selects the JSON Lines baseline and defaults to
`.no-mistakes/postgres-locks.json`; `baseline` is its alias. Automatic
configuration discovery reserves that default path for the baseline. Place a
custom baseline outside the `.no-mistakes/` fragment directory.
`baselineUnanalyzed` is an opt-in boolean (default `false`) that also baselines
counts of unresolved inputs per source site alongside resolved lock-site
keys so a count ratchet can begin before every dynamic query is statically
resolved. Configure helper TypeScript/SQL function names with `helpers`.
TypeScript matches case exactly. PostgreSQL folds unquoted names to lowercase.
Quoted SQL names containing uppercase letters require an exact configured
spelling. Executor selection uses the standard PostgreSQL options, including
`importSpecifier`, `executorNames`, `executorFactoryNames`, `executorTypeNames`,
`executorOptionProperties`, and `executorOptions`. Rule-level `include` and
`exclude` select source files; `sqlInclude` selects SQL files.
Direct executor calls and `.query()` calls inside configured transaction
callbacks are included.
Reassigning `.query` leaves an unresolved site instead of a counted lock.

The baseline is compared with an empty inventory when it is missing, so every
current site is reported as added. With a baseline, newly added sites are
diagnostics. When `baselineUnanalyzed: false`, stale-entry diagnostics are
deferred while any SQL is unresolved, because incomplete inventory cannot
establish which baseline entries were removed.

When `baselineUnanalyzed: true`, the baseline records resolved site keys in
`sites` and unresolved allowances keyed by a stable fingerprint plus duplicate
ordinal in `unanalyzed`, keeping line numbers for diagnostics only. Line-only
edits preserve unresolved keys and pass without baseline changes. Added
resolved sites and new or grown unresolved inputs fail. Unused unresolved
allowances are reported as stale (`stale-baseline`) when the scan completes,
even alongside growth, so a resolved call's allowance cannot be silently
reused by a new unresolved call. Reasons remain available in the baseline and
the inventory report. Whole-file scan failures prevent a baseline rewrite. A
native or embedded SQL parse error also blocks a rewrite when a reviewed lock
from that file disappears. Fix the parse error and rerun to verify which
reviewed locks remain.
When unresolved counts stay within their allowances and `failedScans` is empty,
stale-entry diagnostics report both removed resolved sites and unused
unresolved allowances. `--write-baseline` tightens removed sites and unused
unresolved allowances while unresolved inputs exist. It still refuses additions
or unresolved growth. The structured inventory report groups unresolved inputs
in `unanalyzedByReason` and `unanalyzedByDirectory`. Malformed baseline
contents produce an `invalid-baseline` finding at the baseline path during
`check`. Repair the file before running the standalone inventory.

Set `requireReasonComment` to a comment prefix such as `"lock-reason:"` to
require a reason at every inventoried lock site. `reasonCommentWindow` sets the
number of preceding physical lines to search, including comments on the lock
line. It defaults to `1`. In a query that holds inserted text, such as an
interpolated constant, the lines of a marker written in the SQL are counted in
the SQL, not in the file. A site already in the baseline still needs a marker.
The `NOWAIT` and `SKIP LOCKED` modifier counts use the marker belonging to their
row lock. For example, set `requireReasonComment: "deadlock-safe:"` and use the
same prefix in `postgres-lock-ordering.options.safeDirective` to share a comment.
Leading whitespace in the configured prefix is ignored. A comment containing
only the prefix satisfies the check. The standalone inventory report lists
violations in `unmarked`.

## Valid example

This configuration scopes the inventory to application and migration SQL,
recognizes the configured executor, and follows the named helper:

```yaml
rules:
  - rule: postgres-lock-inventory
    scope: repository
    include: ["src/**/*.ts", "db/**/*.sql"]
    exclude: ["**/*.test.ts"]
    options:
      importSpecifier: "@example/db"
      executorNames: [query]
      executorFactoryNames: [beginTransaction]
      helpers: [reserveJob]
      sqlInclude: ["db/**/*.sql"]
      baselineFile: .no-mistakes/postgres-locks.json
```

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

## Fix

Review the lock and its scope. For an intentional change, run
`no-mistakes postgres lock-inventory --root .` and copy the reviewed site's
`file`, `category`, and `key` from `added` into the baseline's `sites`
array. Commit the baseline change with the SQL change. Review stale entries,
then run with `--write-baseline` to prune them. Restore a deleted tracked
baseline before rewriting it.

Use `--write-baseline` to initialize a missing baseline and add the file to Git.
For incremental adoption, start with application directories or specific TS and
SQL files whose executor SQL is statically analyzable. Narrow the rule's
`include` and `exclude` and keep `sqlInclude` aligned with the selected native
SQL files. Expand the scope as you resolve the remaining sources.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Standard file, line, and next-line `no-mistakes-disable` directives suppress
ordinary rule findings. Inventory counts and baseline membership always include
the physical sites, even when their findings are suppressed. Suppression cannot
hide an added site from the structured inventory or make a baseline update
acceptable.

## Analysis

### Effort

The inventory uses its sole analysis mode at either effort
setting. By default (`baselineUnanalyzed: false`),
it always reports every incomplete SQL site and refuses baseline creation or
pruning while SQL is unresolved. Omit `unanalyzable` and `unanalyzableSql` from
its rule options.

## Related rules

Combine this inventory with
[`postgres-lock-reason`](postgres-lock-reason.md) to require a `lock-reason:`
comment on every lock site,
[`postgres-lock-written-rows-only`](postgres-lock-written-rows-only.md) to review
row-lock targets and transaction ownership, and
[`postgres-lock-ordering`](postgres-lock-ordering.md) to check acquisition order.

## Catalog format

The catalog keeps the default path `.no-mistakes/postgres-locks.json` so
existing configurations still find it. It uses JSON Lines despite the suffix.
The first line is `{"version":2}`. Each following line holds one resolved
site or unresolved allowance. The writer sorts both together by key and ends
the file with a newline. Independent edits can merge without changing commas
on neighboring records. Edits at the same insertion point can still conflict.

Version 1 documents are rejected even on write. To regenerate from a clean,
reviewed revision, temporarily set `baselineFile` to an unused path such as
`locks.next.jsonl`. Run `no-mistakes postgres lock-inventory --write-baseline`,
review all sites and allowances against the old catalog, replace the original
with the new file and restore the setting. Commit the replacement and the
tool upgrade together.

## Order-only locks

Set `requireReasonComment: "lock-reason:"` and keep the category and
`other:` on the marker line. The nearest marker within `reasonCommentWindow`
supplies `reasonCategory` (`ux` or `order`) and the optional upstream name
`other`. The JSON report includes `reasonCounts` when categories occur.
Counts include incomplete declarations. Enable `postgres-lock-reason` to
validate them. The inventory uses line proximity, so review nearby statements
that share a marker window.

## Rust SQLx files

When `importSpecifier: sqlx`, executors and `include` select a `.rs` file, lock
sites (`FOR UPDATE`, advisory locks), configured `helpers` and
`requireReasonComment` markers are inventoried like TypeScript. Helpers match a
direct call (`lock_row(db)`, `ledger::lock_row(db)`) or a method call
(`db.lock_row()`) by terminal name; calls inside macro bodies are not seen.
Reason markers are `//` or `/* */` comments; `///` doc comments never match.

A selected file that cannot be analyzed is reported, never skipped. A whole-file
failure, `Rust source could not be analyzed` (parse error or missing facts),
appears in both `unanalyzed` and `failedScans`. Dynamic SQL
(`executor SQL could not be resolved`) appears in `unanalyzed` only, so a
consumer must read `unanalyzed` to see every gap. Narrow `include`/`exclude` to
silence a path.
