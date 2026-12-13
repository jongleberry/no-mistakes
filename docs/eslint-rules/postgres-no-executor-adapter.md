# `no-mistakes/postgres-no-executor-adapter`

## Why

A callback that only forwards its arguments to a trusted SQL executor hides
that call from static analysis. `run((statement) => read(statement), account)`
builds the statement inside `run` and reaches `read` only through the lambda
parameter, so the executor call is unanalyzable. Passing the function value,
`run(read, account)`, has the same blind spot when the helper has no configured
executor parameter type.

Name the executor on the SQL text inside the helper. That shape is judged:

```ts
function run(account: string) {
  return read(sql`SELECT id FROM orders WHERE account_id = ${account}`);
}
```

A direct configured executor call already exposes its SQL when the first
argument is an inline string, template, or tagged template. In both modes, a
fresh options object in a later argument may carry a proven executor reference
as a session selector:

```ts
async function update(query: QueryExecutor, id: string) {
  await write(sql`UPDATE orders SET archived = true WHERE id = ${id}`, { query });
  await write("UPDATE orders SET archived = true WHERE id = $1", [id], { query });
}
```

Configured imports, stable aliases, namespace members, and proven executor
receivers use the usual executor resolution. Receiver type proofs require typed
linting. This allowance applies to the executor reference in that fresh object;
forwarding callbacks elsewhere in the same call still report. It does not
extend to helper calls, nested or spread options, computed option keys, optional
calls, or constructors.

The SQL must be visible in the first argument. `write({ query })`,
`write(statement, { query })`, and `write({ query }, "SELECT 1")` still report.
SQL visibility here uses the same inline SQL forms as the SQL checks; it does
not prove bind-only interpolation safety or replace those checks.

A helper with a proven configured executor parameter is also judged. With
`executorTypeNames: ["QueryExecutor"]`, passing the executor directly is
allowed:

```ts
import { read, type QueryExecutor } from "@example/db";
function load(query: QueryExecutor) {
  return query("SELECT id FROM orders");
}
load(read);
const loadOptional = (query?: QueryExecutor) => query?.("SELECT id FROM orders");
loadOptional(read);
function loadObject({ query }: { query: QueryExecutor }) {
  return query("SELECT id FROM orders");
}
loadObject({ query: read });
```

Same-file function declarations and `const` arrow/function expressions use the
parameter's declared imported type. Optional and defaulted parameters and inline
destructured properties without property defaults are supported. A shadowed type
name cannot prove the configured type. Forwarding callbacks still report,
including `load((statement) => read(statement))`.

A same-file `const` object literal can expose a method, arrow, or function
property. The receiver must stay private and closed: every reference must be a
direct call of a known own function property, using a static property name.
Literal string or template keys are supported. Aliasing, exporting, returning,
or passing the receiver elsewhere, property writes, spreads, getters, duplicate
keys, optional calls, `this`/`super` access, and direct `eval` keep the target
unproven. Transparent TypeScript casts do not bypass the direct `eval` guard. A `let` receiver or a dynamically selected property also keeps reporting.

```ts
const helpers = {
  load(query: QueryExecutor) {
    return query("SELECT id FROM orders");
  },
};
helpers.load(read);
helpers["load"](read);
```

With typed ESLint, a direct namespace import can also name a stable exported
function or `const` function initializer, such as `helpers.load(read)` after
`import * as helpers from "./helpers"`. The implementation and configured
executor parameter type must be available in the TypeScript program. A namespace
alias or an imported mutable object does not establish this proof. These helper
targets do not add executor names or imports to the configured discovery scope.

A parameter may also use a union when **every** member is a configured executor
type imported from the configured module or `typeof` a configured executor
named import from that module. `QueryExecutor | typeof read` and `typeof read`
are proven; `QueryExecutor | ((statement: unknown) => unknown)` is not. This
works for same-file helpers and, with typed linting, imported helpers. Namespace
imports also qualify: `db.QueryExecutor | typeof db.read` for
`import * as db from "@example/db"`. Parentheses around members or the entire
union do not change proof. Every member must still match: mixed callable types,
same-spelled exports from another module, shadowed namespace bindings, and
nested namespace paths remain unproven. A type-only namespace import can prove
a configured type but cannot prove a runtime `typeof` executor. SQL
checks recognize these proven parameters inside the helper. A `typeof` executor
import follows the same exact `importSpecifier` boundary as `executorNames`;
configured type imports may also come from its subpaths. With explicit
`executorNames` and no module, named executor imports from any module qualify.

Imported helpers require typed linting: configure `@typescript-eslint/parser`
with `parserOptions.project` or `projectService` so `parserServices.program`
is available. The declared parameter must reference a configured type imported
from the configured database module, and its signature must belong to the
imported function declaration or `const` function initializer. The exporting
source must have no direct `eval` call, and no assignments, destructuring writes,
updates, or loop assignments to that helper binding. Writes to a shadowed local
binding do not invalidate the exported helper. Without that information, the
call reports.
The implementation body must also be available in the TypeScript program.
Ambient function declarations and ambient callable variables keep reporting:
their signatures describe a contract but do not expose SQL for analysis.
Contextual function types such as `const run: Helper = query => query(sql)`
do not annotate the implementation parameter and still report.
Structural compatibility, inference, unknown callees, mutable helpers,
overloads, rest parameters, and calls containing spread arguments do not
establish proof.
For example, `load(...[read])` reports; use the explicit argument `load(read)`.
With typed linting, a fresh options object can also target a declared object
parameter. The type checker must resolve the named property to a required field
declared with a configured imported executor type. Interfaces, type aliases,
inherited fields, and named destructured options types are supported. A field
may use a local alias of the configured type; an intersection must resolve to
one unambiguous required field declaration:

```ts
interface QueryOptions {
  query: QueryExecutor;
  limit?: number;
}
function dispatch(options: QueryOptions) {
  return options.query("SELECT id FROM orders");
}
dispatch({ query: read });
const query = read;
dispatch({ query });
```

This proof requires typed linting for both local and imported options types.
Parser fallback programs with module resolution disabled cannot prove named or
imported options contracts, so those arguments keep reporting.
The shared executor discovery also follows these declared properties inside
the helper, including a destructured alias such as
`function load({ query: execute }: QueryOptions)`. SQL checks inspect the
executor calls there. A property may have another name, such as `execute`,
when its declared type proves the same configured executor identity.
Executor uses inside the helper must be direct calls or stable local `const`
aliases that are called directly. Judged `.call`, literal-array `.apply`, and
optional calls are also supported. Returning or storing the options object or
executor value, forwarding it to opaque code, or replacing the property keeps
the incoming call reported. Aliasing or destructuring the whole options object
inside the body is also unproven; call the declared property directly instead.
An optional parameter (`options?: QueryOptions`) or an explicit
`QueryOptions | undefined | null` declares one options object, so a helper such
as `rejectUnresolvable(id, { query })` is accepted, including in a guarded
`if (!row) return rejectUnresolvable(id, { query })`. The accepted property is
the one the checker resolves to a configured executor type on that declared
parameter. An untyped or `any` parameter, a property typed `unknown` or as a
plain function, a union of distinct options types, and a type only inferred
from a default value give no declared contract and keep reporting (an
executor-typed body that calls the property with visible SQL is already
judged by SQL visibility). So does an options object that also escapes in the
helper, for example `stash.push(options)`.
An optional parameter with an inline type (`options?: { query: SessionExecutor }`)
behaves like a required one, including when the body reads `options!.query(...)`.

A shared options interface may declare the executor as optional when the
helper's parameter has a default value. The call site supplies the property
with `{ query }` or `{ query: tx }`, so it is present for that call:

```ts
interface QueryOptions {
  query?: QueryExecutor;
  readOnly?: boolean;
}
async function assertDelivered(id: string, options: QueryOptions = {}) {
  await options.query?.(sql`SELECT ${id}`);
}
async function rejectUnresolvable(id: string, options: QueryOptions = {}) {
  await assertDelivered(id, options); // passed on unchanged
  assert(false, 404, "not found");
}
rejectUnresolvable(id, { query });
```

When the helper passes its `options` binding on as a direct call argument, the
proof is applied to the callee. The callee must be a single non-overloaded
function declaration with a body, an identifier parameter at that position, and
the same declared options type; the chain may span at most four functions and
must not revisit one. The binding must not be written, spread (`{ ...options }`),
cast, stored (`stash.push(options)`) or mutated (`options.readOnly = true`) in
the helper, and spread arguments, constructors, arrow `const` callees and
destructured callee parameters stay unproven. An optional property needs a
parameter default (`options: QueryOptions = {}`) or an optional parameter
(`options?: QueryOptions`): the call site supplies the property in its literal.
Without either, an optional property, a property set to something other than an
executor (`{ query: (statement) => read(statement) }`), a different key
(`{ label: query }`) and a callee with another options type keep reporting.
`options.query!(...)` is the same call as `options.query(...)` and
`options.query?.(...)`. In `"forwarding-only"` mode, a parameter with no default
whose type is an inline `{ query?: SessionExecutor }` or a named options type
clears when the call site passes `{ query }` and the helper calls that property
with proven SQL. Mode `"all"` still reports those passes. `options!.query(...)`
on an imported helper is the same call. A parenthesized assignment
(`(options.readOnly) = true`), a destructuring assignment
(`({ readOnly: options.readOnly } = src)`), and that same target wrapped in
parentheses inside the pattern (`({ readOnly: (options.readOnly) } = src)`)
are writes. A helper that passes its
options object to itself is unproven, and that check does not recurse without
a bound.

### Library executor terminals

The options chain may also end at a configured library executor instead of
`options.query(...)`. The call must name an executor from `executorNames`
imported from `importSpecifier` (`read`, `write`, ...); no name heuristics apply,
and a function that is not configured (`lookup(statement, options)`) keeps reporting.
The options binding is the second argument, passed unchanged or as the first
spread of an object literal followed only by literal scalar overrides:

```ts
async function sendWidget(id: string, options: QueryOptions = {}) {
  await write(sql`UPDATE widgets SET state = 'sent' WHERE id = ${id}`, options);
  await write(sql`UPDATE widgets SET state = 'sent' WHERE id = ${id}`, {
    ...options,
    readOnly: false,
  });
}
sendWidget(id, { query });
```

The binding is judged like a pass-on: writing or storing it, or mutating a
property such as `options.readOnly`, keeps the call reporting. So do
`{ readOnly: false, ...options }`, an override that is not a literal scalar
(`{ ...options, query: other }`), a computed key, and a second spread. The
statement still goes through the SQL proof above in both modes: a trusted-tag
literal with scalar holes. `write(statement, options)` with a received or
dynamic statement keeps reporting.

A single-statement adapter closure that passes its parameter straight through
to such a call is followed when it is an argument of a helper whose executor
parameter is proven, and the helper's own SQL is the proven literal:

```ts
async function selectWidget(id: string, execute: SessionExecutor) {
  return execute(sql`SELECT id FROM widgets WHERE id = ${id}`);
}
async function fromPrimary(id: string, options?: QueryOptions) {
  return selectWidget(id, (statement) => write(statement, { ...options, readOnly: false }));
}
fromPrimary(id, { query });
```

The closure must be non-async with one identifier parameter and either an
expression body or a single `return`. The library call takes at most the
statement and that options value. The options argument must be an unwritten
parameter of the function that encloses the closure, not the closure's own
parameter, optionally spread with literal scalar overrides.
`(statement) => write(statement, statement)` keeps reporting. A closure with more statements, one that transforms the statement
(`write(String(statement), options)`), async or generator closures, options
from another source, and a closure that is not passed directly as an argument
keep reporting as before. A closure without an options argument
(`(statement) => read(statement)`) also keeps reporting.

The receiving helper's parameter may also be a plain function type instead of
an executor type, so a helper that takes `run: (statement: Statement) =>
Promise<unknown>` accepts such a closure. The helper must be a local function
without a rest parameter and call that parameter only with the proven literal
SQL; an imported helper, an untyped or destructured parameter, and a parameter
that is written keep reporting.

An options type whose `query` property is declared inside the configured
library (`QueryOptions` and `QueryExecutor` both declared in
`importSpecifier`'s package, or in the file a relative `importSpecifier`
names) counts as the configured executor when the property's type name is in
`executorTypeNames`. A same-named type declared elsewhere does not.

An options type the file imports from `importSpecifier` (including a re-export
or alias of a type another package declares, such as a path-aliased module that
runs `export type { QueryOptions }` on a third-party type) counts too. The
checker follows the aliases to the `query` property, whose type must resolve to
a declaration named in `executorTypeNames`; no other property may be typed as
one. A lookalike declared locally or imported from another module, a `query`
typed as anything else, an unresolved type and a second executor-typed
property keep reporting.

Both reporting modes judge an executor supplied this way (a defaulted optional
property, or a callee reached through a pass-on) by the SQL it receives, the
same proof `forwarding-only` applies: a trusted-tag literal with scalar holes,
or such a statement extended with `.append(<literal>)`. A dynamic fragment
(`statement.append(column)`) keeps reporting.

### Append chains

A helper that forwards `query(sql`...`.append(COLS).append(sql`...`))` is proven
when the chain's root and every appended fragment are trusted `sql` tags, or a
fragment is a constant: a module-level `const` bound to a trusted `sql` tag whose
uses in this file are only the initializer and arguments of `.append(...)`.
`COLS.append(...)`, passing the constant to another call, or any other same-file
read counts as mutation. A constant declared in the helper's file may
interpolate scalars. An imported interpolation-free module-level `const`,
including `import * as ns` member access, a string computed member, and a
renamed or default import, is accepted here. This rule does not read other
files. Cross-file writes, rebinds, namespace escapes (`Object.assign`,
`Object.values`, `Reflect`, a non-string computed key, `require`, dynamic
`import`, and `export *`) are reported by
[`postgres-sql-fragment-escape`](../rules/postgres-sql-fragment-escape.md) when
`check` runs that rule with a non-empty `trustedSqlTags` list. An empty list
reports nothing, so an ESLint-only run, or a Rust run that never sets
`trustedSqlTags`, accepts an imported fragment that another file escapes.
Without type information only constants
declared in the same file and never exported are proven. A `!` or `as`
assertion around an otherwise append-only use still disproves it, and the chain
reports.

An `export =` assignment, `eval` of a string, and a `globalThis` write that never
names the binding are not tracked, so a mutation through them does not disprove
the constant.

```ts
const COLS = sql`id, state`;
async function appendOnly(id: string, query: SessionExecutor) {
  await query(sql`SELECT `.append(COLS).append(sql` FROM widgets WHERE id = ${id}`));
}
```

An appended parameter, `let`, call result, string constant, a constant that is
mutated in this file, a same-file constant whose tag has non-scalar
interpolations, or a constant used as the chain root (`COLS.append(...)`
mutates it) keeps reporting.

Structural callable lookalikes, computed keys, and objects
containing a spread still report. Nested containers such as
`dispatch({ nested: { query: read } })` and forwarding callbacks remain
unproven. Use an explicit required executor property or name the executor inside
the helper.

An executor can also be a key in a typed built-in collection. A stable receiver
typed as the standard-library `Map` or `WeakMap` accepts argument zero of
`.get`, `.set`, `.has`, and `.delete`; `Set` and `WeakSet` accept argument zero
of `.has` and `.delete`. These operations do not invoke the key:

```ts
const locks = new WeakMap<QueryExecutor, object>();
locks.set(read, {});
locks.get(read);
locks.delete(read);
```

This requires typed linting and an unchanged built-in method. The receiver must
come from a proven built-in allocation or a stable alias of one. A parameter
annotation alone cannot prove that a custom implementation was not supplied.
The key type need not name an executor: native `new Map()` and
`Map<any, any>` allocations can also prove a key operation.
Unknown receivers, same-named custom collections, overridden methods, escaped
receivers, and spread or computed calls still report. Storing an executor as a
value, such as
`locks.set(otherKey, read)` or `set.add(read)`, still reports because it can be
retrieved and called later. Put data in the value slot instead.
Assignments to aliases and storage inside another collection can expose a
receiver to method replacement, so key uses of those receivers keep reporting.

These call shapes are also judged:

```ts
read(sql);
const exec = read;
exec(sql);
(flag ? read : write)(sql);
tx(sql);
tx.query(sql);
db.read(sql);
const { query } = tx;
query(sql);
read?.(sql);
read["call"](null, sql);
read["apply"](null, [sql]);
```

`const` is required for an imported-executor alias. A `let` binding and
`(flag ? client.query : read)(sql)` are not judged. Analysis does judge a const
alias of a scoped factory or typed parameter: `const t = tx; t(sql)` and
`const t = tx; t.query(sql)` are offset. This rule does not suggest that alias;
its message names `tx(sql)` or `tx.query(sql)`. An untyped `client.query(sql)`
has no receiver provenance, so it is not a judged offset.

This rule is opt-in. It is not part of `configs.recommended` or `configs.strict`.
It does not ban ordinary object mutation; that is [issue #2219](https://github.com/jongleberry/no-mistakes/issues/2219).

## Disallowed

```ts
import { read, write, type Tx } from "@example/db";

declare function run(exec: (statement: string) => unknown, account: string): unknown;
declare class Runner {
  constructor(exec: (statement: string) => unknown);
}

export function list(account: string, flag: boolean, tx: Tx) {
  run((statement) => read(statement), account);
  run(flag ? read : write, account);
  run(read, account);
  run(tx.query, account);
  run(flag ? read : other, account);
  run((statement) => (flag ? read(statement) : normalize(statement)), account);
  const selected = flag ? read : write;
  run(selected, account);
  const adapter = (statement: string) => read(statement);
  run(adapter, account);
  function forward(statement: string) {
    return read(statement);
  }
  run(forward, account);
  new Runner(read);
  new Runner((statement: string) => read(statement));
  run({ exec: read }, account);
  run([read], account);
  run(read.bind(null), account);
  run(read ?? write, account);
  run(flag && read, account);
  run(flag === 1 && read, account);
  run(typeof flag && read, account);
}
```

Passing an executor value to an unproven helper is reported and not rewritten.
The message names the executor inside the helper (``read(sql`…`)``, or ``write(sql`…`)``) instead of
passing it. That call form is for an executor type that has call signatures. A
configured type with none, such as a pool client passed as `query.client` or
`transaction.client`, is named inside the helper without a call form, or as
``client.query(sql`…`)`` when the type has a `query` method. A `const` bound to
a conditional of executors also names
``(flag ? read : write)(sql`…`)`` when every branch is an identifier executor.
`run(read, account)` is not a judged rewrite when `run` has no proven configured
executor parameter. The same passed-value report
covers a fresh object property or array element, a `new` argument, and
`read.bind(null)`. The rejected quote keeps the property or element around
that executor (`run({ exec: read }, account)`, `run([read], account)`).

A `function` declaration is followed when that binding is never assigned and
no direct `eval` can reach it. A TypeScript overload signature is not a second
definition and does not block that rewrite. The message matches the `const`
arrow form. `read ?? write` and `read || write` name only `read`: a proven
executor is never nullish or falsy, so the right operand is not the value.
`read && write` names only `write`. `flag && read`, `flag === 1 && read`,
`typeof flag && read`, and `flag ?? read` name only `read`, not the whole
expression. A left operand that might be nullish reports the same way unless
it is provably never nullish: `void 0 ?? read`, `client.flag ?? read`,
``tag`q` ?? read``, `this ?? read`, and `new.target ?? read` (inside a plain
function) name only `read`. `typeof` and `new` are always truthy, so
`typeof flag && read` and `new Runner() && read` always pass `read`. A
comparison, `!`, unary `+` or `-`, or a sequence can be truthy or falsy, so
those left operands are followed too (`!flag && read`, `+account.length && read`,
`(account, flag) && read`).

A conditional reports when any branch is an executor. The message names only
those branches (``read(sql`…`)`` for a passed value, `read(sql)` inside a
callback), not the unknown branch (`other`, `normalize`, or an untyped
`client.query`) and not ``(flag ? read : other)(sql`…`)``, which would claim that
branch is an executor. Deleting the unknown branch is not a suggested rewrite.

Conditional executor selection written at the call is reported the same way,
still without a rewrite. The message names `read(sql)` or `write(sql)`, and
`(flag ? read : write)(sql)` when every branch is an identifier executor. It
also names `run(read, account)` and says that passing the function is not a
judged rewrite. The same report, still without a rewrite, covers a different
receiver or `this`, an arity or rest change, a side effect, an async or
generator wrapper, and a type assertion. A `const` whose initializer is that
kind of callback is reported too.

## Allowed

```ts
import sql from "sql-template-strings";
import { read, write } from "@example/db";

declare function run(exec: (statement: string) => unknown, account: string): unknown;

export function list(account: string, flag: boolean, client: { query: (sql: string) => unknown }) {
  read("SELECT id FROM orders WHERE account_id = $1");
  const exec = read;
  exec("SELECT id FROM orders WHERE account_id = $1");
  (flag ? read : write)("SELECT id FROM orders WHERE account_id = $1");
  // Not a judged offset: this receiver has no configured type or factory proof.
  client.query("SELECT id FROM orders WHERE account_id = $1");
  function load(account: string) {
    return read(sql`SELECT id FROM orders WHERE account_id = ${account}`);
  }
  // A zero-argument thunk forwards nothing.
  run(() => read());
  // A shadowed name, another module, or a callback that changes the argument
  // is not an unchanged forwarder.
  client.execute((statement: string) => statement.trim());
}
```

Not followed, not safe: a missing report is not a judgment that the adapter is
safe. The rule does not follow a stored object or array (properties can
change), a property read, a spread element, a getter or setter, or a private
method. It does not follow `read.bind` passed without calling it, or `.bind`
on a callback. `read?.bind(null)` and `read.bind?.(null)` are that bind when
the chain runs. A string, expression-free template, or immutable `const` string
binding is a static key (`db["read"]`, ``db[`read`]``, `const key = "read" as
const; db[key]`, `read["call"]`, ``read[`apply`]``). Namespace provenance is
preserved through TypeScript casts (`const alias = db as typeof db`), `const`
rest copies (`const { ...rest } = db`), object spreads (`{ ...db }`), and
nested destructuring (`const { nested: { read } } = { nested: db }`). A
non-`const` or parameter computed identifier key (`db[name]`, `read[name]`) is
not a static name. `.bind`
with arguments after `this` (`read.bind(null, account)`) is not followed:
those arguments are prepended, and `read(sql`…`)` would drop them. A function
declaration that is assigned, or that shares its scope with direct `eval`, is
not followed. A function expression's inner name is not followed; the `const`
binding is the one this rule judges. A left operand that cannot select the
executor stays silent. `typeof flag || read` and `new Runner() || read` are
always the left side. `typeof flag ?? read`, `flag === 1 ?? read`,
`` `x${flag}` ?? read ``, `[] ?? read`, `new Runner() ?? read`, and
`!flag ?? read` stay silent. `typeof`, an untagged template, `new`, an array,
object, or function literal, a comparison or other binary expression,
`!` or unary `+` `-` `~`, `delete`, an update expression, and dynamic
`import()` are never nullish. `void` is always `undefined`, so
it is not in that set. Literal operands are folded:
`0 && read`, `1 || read`, and `0 ?? read` are silent because that executor is
not the value. An untyped `client.query` under a configured module is not
named, including when it appears in these shapes.

```ts
const options = { exec: (statement: string) => read(statement) };
run(options, account);
run(options.exec, account);
const fns = [read];
run(fns[0], account);
run(((statement: string) => read(statement)).bind(null), account);
run(read.bind(null, account), account);
function adapter(statement: string) {
  return read(statement);
}
adapter = other;
run(adapter, account);
run(typeof flag || read, account);
run(new Runner() || read, account);
run(flag === 1 ?? read, account);
run(`x${flag}` ?? read, account);
run([] ?? read, account);
run(new Runner() ?? read, account);
run(!flag ?? read, account);
run(flag++ ?? read, account);
run(import("m") ?? read, account);
const obj = { k: true };
run(delete obj.k ?? read, account);
run(0 ?? read, account);
```

## Related rules

- [`postgres-cursor-call-contract`](postgres-cursor-call-contract.md) requires
  direct, attributable cursor calls.
- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) keeps
  transaction lifecycle in the owning helper.
- [`postgres-no-unbounded-query-fanout`](postgres-no-unbounded-query-fanout.md)
  bounds concurrent mapped queries.
- General object mutation is tracked separately in
  [issue #2219](https://github.com/jongleberry/no-mistakes/issues/2219). This
  rule does not report ordinary property writes.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/postgres-no-executor-adapter.md)
