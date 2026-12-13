# `no-mistakes/postgres-no-executor-adapter`

## Options

```js
{
  "no-mistakes/postgres-no-executor-adapter": [
    "error",
    { importSpecifier: "@example/db" },
  ],
}
```

| Option                 | Default                                                    | Purpose                                                                                             |
| ---------------------- | ---------------------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| `importSpecifier`      | `""`                                                       | Select the database import boundary.                                                                |
| `executorNames`        | `query`, `read`, `write` with a module; required otherwise | Select named executors.                                                                             |
| `executorFactoryNames` | `[]`                                                       | Select imported executor factories.                                                                 |
| `executorTypeNames`    | `[]`                                                       | Select imported executor types.                                                                     |
| `trustedSqlTags`       | `[]`                                                       | Select SQL tags, including default imports, whose templates expose SQL in `"forwarding-only"` mode. |
| `nonWritingCallees`    | `[]`                                                       | Trust exact imported non-writing callees in `"forwarding-only"` mode.                               |
| `mode`                 | `"all"`                                                    | Use `"forwarding-only"` to narrow reports to forwarders and hidden SQL.                             |
| `unanalyzable`         | `advise`                                                   | Report a dynamic module used as a configured executor. `ignore` omits only that finding.            |

- `importSpecifier` identifies the database module and defaults to empty.
  Configure your database module explicitly. Named executor imports must come
  from that exact module. A subpath such as `@example/db/read` does not match
  `@example/db` for `executorNames`. `const db = require("@example/db")`,
  `import db = require("@example/db")`, and `const { read: r } = db` are the
  same namespace executors as `import * as db`. Passing `db.read` or `r`
  reports `passed`. A dynamic `require(flag)` passed as `db.read` is
  `unanalyzable`, including when a conditional selects it. A logical or
  conditional expression can still report a proven executor alongside that
  diagnostic. `ignore` suppresses only the uncertainty. A `let` destructure
  of that require stays quiet. A local function with the same name stays quiet. `advise`
  and `report` use the same message.
- `executorNames` lists checked executor names. It defaults to `["query",
  "read", "write"]` with a configured module. Without a module, supply
  `executorNames` explicitly. An empty list selects no named executors. A
  renamed import matches the imported name and the direct form uses
  the local name.
- `executorFactoryNames` lists imports whose call result bound with `const`,
  `let`, `using`, or `await using` is an executor inside the declaring block. It
  defaults to `[]`. `var` is not a scoped executor.
- `executorTypeNames` lists imported type names whose annotated parameters
  (including optional and inline-destructured ones) are executors inside the
  declaring function. A computed type key is a member only when that key is a
  literal. It also proves supported helper argument slots described
  above, including proven required options-object fields with typed linting.
  It defaults to `[]`.
- `mode` is `"all"` by default. Set `"forwarding-only"` to report forwarding
  callbacks and blocked or unproven SQL paths while allowing a stable same-file
  helper to receive an executor directly or in a fresh options object when
  every use of that parameter calls it with a literal SQL string or static
  template. With typed linting, the same check applies to imported helpers.
  A helper that calls the executor with a received or composed SQL fragment
  still reports. This option changes only this rule.
- In `"forwarding-only"` mode, a same-file helper may also pass its executor
  parameter on, unchanged, as a plain argument to another same-file helper. The
  callee is proven only when every hop is itself proven, with the same literal
  SQL, hole-safety and executor-use checks: any other use of the parameter (a
  store, a closure return, an escape, a reassignment, a spread or an unresolved
  or overloaded callee) keeps the call reported. Hops may sit in loops and run
  one after another. Every `run(...)` in the helper must prove its SQL; a helper
  that runs two proven statements stays proven, and one dynamic call among them
  reports. The check is depth-bounded (eight nested helpers, counting the helper
  the call site checks) and a cycle between helpers is unproven. A ninth nested
  helper stays unproven. A `for...of` const bound to an element of a
  parameter, or to a primitive, is a proven projection or scalar when nothing
  writes it in a same-file helper; an imported helper's loop binding stays
  unproven and reports, as does an interpolation that uses any other iteration
  value. A
  `const summary = await load(query, id)` result, where `load` is a proven
  helper called with a typed executor parameter, is a valid projection receiver
  for a later helper under the same typed field proof.
- Those hop arguments may also be built from the executor's own rows or from a
  proven helper. `rows.map((r) => r.id)` and
  `rows.map((r) => ({ a: 1, b: r.id, c: "x" as const }))` are accepted when
  `rows` is a never-written `const { rows } = await query(...)` of a typed
  executor, the callback is a single arrow expression, and every projected
  field passes the same typed scalar proof as a direct projection. The awaited
  result of a proven helper called with the same executor is accepted whether
  or not it is scalar (for example `number[]`), inline as
  `deliver(await build(ids, query), query)` or through a const. A mapped array
  or result binding that is later mutated or reassigned reports. A write after
  the use does not invalidate that earlier use. When the call passes one or more
  executor roots, the rows must come from one of those roots; a call that passes
  no executor still accepts rows from any executor parameter.
  Rows read from an untagged template stay scalars when mapped to a primitive
  field; `"forwarding-only"` judges that dynamic statement on its own.
  A callback
  with a block body, a side effect or more than one expression, whole rows
  (`rows.map((r) => r)`), spreads of a row, non-scalar fields, other receivers,
  a result of an unproven helper and dynamic SQL in any hop keep the call
  reported.
- `trustedSqlTags` defaults to `[]`. Each entry has `module` and `name`.
  In `"forwarding-only"` mode, a direct tagged template is visible SQL only
  when its tag resolves to that configured import and the template starts
  with non-empty static text. When a template interpolation comes from a helper
  parameter, the rule follows stable local bindings to that parameter and checks
  the value supplied at the call. A received SQL fragment or an opaque value
  keeps the call reported; a proven primitive scalar, including a literal or
  stable scalar binding, stays a placeholder. Later writes make a binding
  unproven. A possibly `undefined` value is unproven when it can activate a
  SQL-fragment default parameter. Other modes accept this option for shared
  executor configurations without using it.
  Configure `name: "default"` for `import sql from "sql-template-strings"`;
  named imports use their exported name. For a static object argument, the
  same scalar or fragment check follows a destructured property such as
  `function search({ where }, query)` or `const { where } = options` inside
  the helper. Computed keys, spreads, and unknown objects remain unproven.
- With typed ESLint, a stable object parameter can supply a required primitive
  data field as a bind value. The checker must resolve one unambiguous data-field
  declaration and prove a string, number, boolean, bigint, null, or a union
  entirely composed of those primitives. This includes
  named aliases and interfaces, inherited required fields, direct member reads,
  and one-level local or parameter destructuring (including renamed bindings).
  A scalar helper argument such as `input.id` uses the same proof when the
  helper interpolates that value directly. A property interpolation requires
  proof of that named property; a scalar argument alone cannot supply it. Every
  branch of an object union must have the required primitive field. Existing default
  parameter handling still determines whether `undefined` is accepted.
- A `const` local is a valid projection receiver, with the same proof as a
  parameter, when it is initialized from a parameter, an element or member of
  a parameter (`const notice = rows[0]!`), or an element of a row set
  destructured from `await query(...)` where `query` is a parameter typed with
  a configured `executorTypeNames` entry, or a `const` or `await using` bound to
  `await factory()` where `factory` is an imported `executorFactoryNames` entry
  (`const tx = await beginTransaction()`, then `const { rows } = await tx(statement)`).
  The parameter's type must be that configured import: a same-named local type,
  an import from another module, and a string-literal import name
  (`import { "beginTransaction" as open }`) do not count. The parameter must not
  be reassigned, and `const next = query` does not carry the executor identity.
  That factory binding is an executor root like the typed parameter, as long as
  it is never reassigned, not a `let`, and not passed to another function before
  the projection. A shadowed local with the factory's name, a factory missing
  from the list, a call that is not awaited, and a reassigned `let` stay reported.
  A closure that captures the factory result before the projection also reports. The local's type must supply the
  required primitive field, and neither the local nor its source parameter or
  row set may be written, aliased, iterated, passed to a writing callee, or
  otherwise escape anywhere in the function. A `let`/`var` local, a local
  initialized from `any`, an unknown call, or another function's result, and a
  shadowing declaration remain reported. An assertion between declaration and
  projection (`assert(notice, 404)`) is judged by the assertion proof below.
  The same proof covers a `const` local initialized from another proven `const`
  local (`const first = rows[0]!; const notice = first`), a destructured field of a
  proven receiver (`const { id } = notice`; a later write to `notice.id` cannot change
  the copied `id`), and a field of a `const` object literal read once with no
  spread, computed key, getter, write, or escape (`const notice = { id: "a" }`,
  then `notice.id`). A write to the source before the destructuring, a `let`,
  a computed key, a spread, or a second use of the literal stays reported. The
  proof requires the field to be primitive-typed, which is why a later write
  through the source cannot change the copy.

  An early-exit guard also proves a nullable local: `if (!row) return null`,
  `if (!row) throw …`, `if (!row) return reject(id, query)` and
  `if (row == null) …`, `if (row === undefined) …` and `if (row != null) { … }`
  are plain reads of the local (the local on the left, `null` or `undefined` on
  the right, as the `if` test or an operand of `||` / `&&` in it, such as
  `if (!row || row.locked) return null`), and the checker's narrowed type at the
  projection decides. The projection is accepted only when the guard always
  exits or encloses it, so the local is non-nullable there. A guard that does
  not exit (`if (!row) log()`), a guard on another variable, a guard after the
  projection, a write to the local before it, a reversed comparison
  (`null === row`), a comparison with anything else (`row === other`,
  `row > 0`) and a `!row` that is not an `if` test (`!row ? a : b`) stay
  reported.
  The write, escape, alias or writing-callee check is per projection site: only
  uses between the declaration and that projection, in source order, invalidate
  it. A later `return notice`, a later SQL interpolation, or a later scalar
  projection (`markNotice(notice.id, query)`) leaves earlier projections proved,
  while a later write still invalidates every projection after it. A use inside a
  loop that also contains the projection counts as before it, including when the
  const is declared inside the loop, unless the const is rooted at a binding
  declared inside that same loop (a fresh object each iteration); a write through
  `const row = rows[i]!` to `rows` declared outside the loop still reports. A use
  inside any function closure counts regardless of position; a projection inside
  a closure of the declaring function is checked against every use.
  Parameter receivers (`widget.id` where `widget` is a parameter) follow the same
  per-projection rule: a later use of the parameter does not invalidate an earlier
  projection, while a write, escape or alias that may precede it does. Primitive
  member arguments of one call (`pair(query, widget.id, widget.ownerId)`) do not
  invalidate each other; an object member argument (`stash(widget.nested)`) before
  the projection still does. A scalar read bound to a `const`
  (`const id = row.id`) is not an alias of the row, so later projections such as
  `const ownerId = row.ownerId` stay proved; `const copy = row` still is one.
  Several read-only element consts from the same root
  (`const a = rows[0]; const b = rows[1]`) do not mutate it. A write through one
  of them does. A class field initializer is its own boundary, so a write in the
  outer function after the class expression still counts: the field runs when the
  class is constructed. A const declared inside a loop is a fresh object only
  when its root's initializer is an awaited call. `const rows = cache` inside the
  loop is not fresh. A projection in the loop header is invalidated by a write
  in the loop body. A destructured callback parameter of
  `map`, `flatMap`, `forEach`, `filter`, `find`, `some`, or `every` on a row
  array is that row's field: a primitive field proves and a `Date` field reports.
  An index signature does not prove a named field. A type parameter whose
  constraint declares that required primitive field does (`T extends { id: string }`).

- An object-literal argument is proved property by property with the same checks as
  a positional argument: `markWithInput(tx, { id: row.id, ownerId: row.ownerId, at })`
  is accepted when the executor is a typed parameter or a configured factory root
  and every property the helper reads is a proven projection or an accepted scalar.
  Row-derived shorthand (`{ id }`) requires a proven projection binding.
  Non-row shorthand (`{ at }`) follows the same scalar checks as a positional
  argument. These stay reported: a spread (`{ ...row }`), the whole row
  as a value, a computed key, a call on the row or a write to it
  (`row.id.toString()`, `(row.id = x)`), and an object literal stored in a variable
  and mutated or passed on before the call.
- The primitive-type requirement applies to values read from the row. A value
  unrelated to the row is judged exactly as a positional argument is, and a
  property and a positional argument now use one check. Before this change, both
  rejected a non-row `Date` (`markWidget(row.id, at, tx)` with `at: Date`, or
  `{ id: row.id, reviewedAt: at }`). Both now accept a non-row bind value that is a
  primitive or the built-in `Date`: a parameter typed that way (with or without
  a default such as `at = new Date()`), a `const` bound to `new Date(...)`, or an inline
  `new Date(...)` whose arguments are proven scalars. This is sound because a
  `Date` is a bind value, never a SQL fragment, and a value that does not come
  from the row cannot carry stale row data. A branded string
  (`string & { readonly brand: "Id" }`) is not a primitive scalar. A `??` test
  (`if (row ?? fallback)`) is not a null guard, so the row stays unproven.
  A `Date` parameter or `const` binding is accepted only when it has no writes or
  potentially mutating escapes. Calling or extracting a method on the `Date`,
  including `at.getTime()` or `at.toISOString()`, counts as a possible write
  because a subclass can override or bind the method.
  Truthiness conditions such as `if (at)` or `at ? … : …`, comparisons to
  `null` or built-in `undefined`, strict identity comparisons, and the unary
  operators `!`, `typeof`, and `void` count as reads. Each `Date` bind
  interpolation in a trusted SQL tag counts as a read, including in a fragment
  containing only a placeholder. Forwarding proof still requires a nonempty
  literal SQL head for the executor's tagged-template argument.
  These stay reported, in both positions: a `Date` or other non-primitive row
  field (`row.at`, `new Date(row.at)`), the row, the rows, or an alias of either,
  an object derived from the row (`{ ...row }`, `Object.assign({}, row)`, a local
  built from row fields and then mutated), a shadowed `Date`, and a non-row object
  or array, whose contents cannot be proved free of SQL fragments. `string | null`
  row fields still prove.
- In the default `mode: "all"`, a call that omits an optional field reports
  (`put(tx, { id: row.id })` where the callee type declares `ownerId?: string`,
  including `put(flag ? left : right, { id: row.id })` when both branches are
  configured executors). In `"forwarding-only"` mode that omission reads as
  `undefined` and proves, because nothing row-derived reaches it. Extra
  optional fields the callee never
  binds into SQL stay silent. An inline `new Date()` still proves. These stay
  reported: a required property, a spread, a `__proto__` key, an object that
  is not written inline at the call,
  `{ id } as Req` when `Req` requires the omitted field, and an omitted field
  fed to `.append(input.note ?? '')`. When the callee binds every field, a row
  `Date`, a row array, a non-row object, and a mutated `Date` still report.
- Two shapes are silent today by design, not by proof: a root whose factory is not
  in `executorFactoryNames` (`declare function openOther(): Promise<SessionExecutor>`)
  and `const pending = beginTransaction(); const tx = await pending`. Neither is
  an executor root the rule recognizes, so the call is never judged. For an
  unlisted factory imported from the configured module, add its name to
  `executorFactoryNames`. For a stored promise, await the configured factory call
  directly (`const tx = await beginTransaction()`).
- Passing that object whole to another call preserves the projection proof only
  when typed ESLint resolves a single stable, visible synchronous function
  declaration whose matching parameter has required primitive data fields and
  only reads them directly or uses one-level destructuring into scalar `const` bindings.
  Its body must consist of scalar expressions, constants, returns, and simple
  `if`/block control flow. Other calls, external property reads, writes, deferred
  code, and loops remain unproven, even when the formal parameter itself is not
  assigned. Other arguments must also be side-effect-free scalar literals,
  unwritten primitive parameters, or bounded scalar `const` initializer chains;
  calls and property/getter reads in those arguments remain unproven.
  This applies before or after the projection, also
  across source imports. A readonly annotation alone is not evidence: mutable
  implementations, ambient declarations without the assertion proof below,
  unknown/`any` callees, captures,
  storage, aliases, and field writes remain unproven. Default/rest/optional
  parameters, overloads, optional/spread calls, methods, and computed access are
  outside this narrow call proof. Calls through captured or reassigned bindings
  do not gain an exemption merely because they appear after a value read.
- With typed ESLint, an assertion signature can preserve an otherwise proven
  object projection:
  `asserts value` or `asserts value is T` must assert the parameter at the exact
  position where the object is passed directly. Ambient declarations are
  trusted as typed contracts. Visible implementations must use only simple
  guards, throws, and bare returns; other calls, writes, and captures are
  unproven. A throw may decorate a fresh built-in error with scalar metadata:
  `throw Object.assign(new Error("assertion failed"), { status })`.
  This requires the unchanged built-in `Object.assign`, `Object`, and `Error`
  in both the assertion module and its caller. Prototype references and
  escapes of these intrinsics remain unproven because inherited setters can
  run during assignment. Metadata must be own, static data properties with
  literal or proven primitive parameter values; getters,
  spreads, computed keys, and object values remain unproven. This writes only
  the fresh error, not the asserted object. General `Object.assign` calls,
  including writes to an assertion parameter, remain unproven.
  Guards can check the parameter itself, such as `if (!value)`, but cannot read
  object fields. A field check such as `typeof value.id !== "string"` remains
  unproven even when TypeScript narrows the object; optional fields also fail
  the ordinary reader proof. A built-in `Error` constructor must remain
  unchanged in both the assertion module and its caller.
  Overloaded assertions qualify only when every call signature asserts the
  same argument position. A visible implementation must still pass the body
  proof, and mixed assertion/boolean overloads remain unproven.
  An assertion about another argument, an ordinary boolean return, `any`, or
  `unknown` does not establish this proof. Passing the same object again in
  another argument remains
  unproven. Other arguments must satisfy the side-effect-free scalar checks
  above. Assertions do not widen the caller-side projection contract: every
  caller union member must still provide the required scalar field.
- `nonWritingCallees` defaults to `[]`. Each entry has `module` and `export`;
  use `export: "default"` for a default import or the exported name for a
  named import. Stable function declarations and `const` function initializers
  are supported. Matching uses the exact import binding, never the local name;
  type-only import or re-export paths cannot prove a runtime callee.
  A shadowed binding or an import from another module does not match.
  This is an explicit trust boundary: configure only functions you trust not
  to mutate, retain, or capture the directly passed object. A configured
  helper may have a known `void` or boolean return type: configuration trusts
  its non-writing contract, but that return type supplies no narrowing.
  Without configuration, a `void` or ordinary boolean signature proves nothing.
  Configuration does not turn `any` or `unknown` into a proven callee.
  Reassigned bindings, spread calls, object captures, unsafe other arguments,
  and writes between the assertion and SQL projection remain unproven.
  Assertion signatures and this option preserve bind-value analysis only in
  `"forwarding-only"` mode; default `mode: "all"` is unchanged.
- This proof applies only to interpolations of configured parameterized trusted
  tags. A field passed as statement text, string concatenation, an interpolated
  raw template, an untrusted tag, a SQL/statement object, `any`, or `unknown`
  remains unproven. Optional or missing fields, getters, computed or nested
  projections, private members, casts standing in for type proof, and mutated or
  escaped objects also remain reported. Loop targets such as `for (input.id of ids)` and
  `for (input.id in ids)` count as writes. A reassigned destructured binding is
  unproven in both local and imported helpers. Without a TypeScript program, the existing
  literal-object and scalar-parameter controls keep their syntax-only proof;
  the new typed-field proof is unavailable. Default `mode: "all"` is unchanged.
- Imports for the two scoped options above match `importSpecifier` and its
  subpaths (`@example/db/types` for `@example/db`), not sibling packages such as
  `@example/dbx`. A relative import matches only when it resolves into that
  package. If the package root cannot be determined, relative imports do not match.
- A configured module matches `.query` only when the receiver is a configured
  import, a scoped factory or typed parameter, or a `const` alias of one.
  An untyped `client.query` is not an executor. Without a module, `.query`
  matches every member only when `executorNames` includes `query`.
  Unbounded-fanout and nonliteral-registry-key checks use this same receiver
  boundary; a class method merely named `query` is not enough.
  `postgres-no-manual-transaction` does not: when `executorNames` includes
  `query`, it matches every statically named `.query(...)` call, including an
  unproven class or client method.
  `import * as db` matches `db.read` when `read` is an executor name and the
  module is `importSpecifier` (a subpath does not match). `const { read } = db`
  is that export. `const { query } = tx` is `tx.query` when `tx` is a proven
  receiver. A computed identifier key, a property default, `let` or `var`, and
  a default import are not those executors. A member named `call` on the
  namespace is that executor, not `Function.prototype.call`, when `call` is the
  configured name.
- Omitting both `importSpecifier` and `executorNames` is a configuration error.
  Set `executorNames: []` to select no executor calls. The option schema sets
  `additionalProperties: false`, so ESLint rejects an `extraExecutorNames` key
  as a configuration error.

For example, with `mode: "forwarding-only"`:

```js
{
  "no-mistakes/postgres-no-executor-adapter": [
    "error",
    {
      importSpecifier: "@example/db",
      executorTypeNames: ["QueryExecutor"],
      trustedSqlTags: [{ module: "sql-template-strings", name: "default" }],
      nonWritingCallees: [{ module: "@example/assertions", export: "default" }],
      mode: "forwarding-only",
    },
  ],
}
```

```ts
function load(query) {
  return query("SELECT id FROM orders");
}
load(read); // allowed: the executor call names visible SQL
load((statement) => read(statement)); // reported: forwarding callback

function search(fragment, query) {
  return query(fragment);
}
search(sql`SELECT id FROM orders`, read); // reported: SQL is hidden from the executor call

function filter(where, query) {
  return query(sql`SELECT id FROM orders WHERE ${where}`);
}
filter(sql`active = true`, read); // reported: the helper receives a SQL fragment
filter(true, read); // allowed: the helper receives a scalar placeholder

function filterOptions({ where }, query) {
  return query(sql`SELECT id FROM orders WHERE ${where}`);
}
filterOptions({ where: sql`active = true` }, read); // reported: fragment in a destructured property
filterOptions({ where: true }, read); // allowed: scalar in a destructured property
```

With a configured trusted `sql` tag, required primitive fields are placeholders,
not statement text:

```ts
type Input = { id: string };
function count(query: QueryExecutor, input: Input) {
  const { id } = input;
  return query(sql`SELECT count(*) FROM sample WHERE id = ${id}`);
}
function load(input: Input) {
  return count(read, input); // allowed with typed ESLint
}
```

A typed assertion can narrow optional input before its field becomes a bind
value. This synthetic example uses the configured tag and assertion import:

```ts
import sql from "sql-template-strings";
import assert from "@example/assertions";
import { read, type QueryExecutor } from "@example/db";

type Notice = { id: string };
function count(query: QueryExecutor, id: string) {
  return query(sql`SELECT count(*) FROM sample WHERE id = ${id}`);
}
function load(notice: Notice | undefined) {
  assert(notice);
  return count(read, notice.id);
}
```

Here the assertion export has an `asserts value` signature. At `notice.id`,
the receiver `notice` must narrow from `Notice | undefined` to `Notice`.
The rule then checks that `id` is a required scalar field, with type `string`;
the wider input annotation alone cannot prove that projection. A signature
`asserts value is Notice` can similarly narrow to the required data shape. A cast is not a substitute, and a subsequent
write or escape invalidates the proof. A configured helper returning `void` or
boolean preserves the non-writing contract but supplies no TypeScript narrowing
itself.

The mode also accepts a fresh object such as `load({ query: read })` when a
stable local helper calls that property with visible SQL. It does not infer
contracts from names, callable structural types, mutable helpers, or imported
implementations without typed linting. Under Oxlint, including `--type-aware`,
JavaScript plugins receive no TypeScript program. Imported callees therefore
cannot be proven and keep reporting. Use ESLint with
`@typescript-eslint/parser` and `parserOptions.projectService` for this rule.
Interpolated raw templates and arbitrary tagged templates are unproven in this
mode. Configure a trusted SQL tag when placeholders are needed. A conditional
argument with only configured executor branches is allowed when the local or
typed imported helper names visible SQL; an unknown branch still reports.

## Fix

This rule does not autofix and does not offer a suggestion. Replacing the
adapter with `run(read, account)` requires a proven configured executor
parameter on `run`; otherwise the statement inside `run` stays unchecked. Name
the executor inside the helper instead:

```ts
function run(account: string) {
  return read(sql`SELECT id FROM orders WHERE account_id = ${account}`);
}
```

The message for a passed executor names that shape (``read(sql`…`)``, and
``const exec = read; exec(sql`…`)`` when the executor is an imported identifier).
It does not rewrite the call. A configured executor type with no call signatures
does not use that call. The message names the executor inside the helper and,
when the type has a `query` method, names ``client.query(sql`…`)``. A union of
a call signature and a `query` method names both
(``client(sql`…`) or client.query(sql`…`)``). So does a configured generic
alias whose type argument is constrained to that union. A union that includes
a type with neither form omits the form. Typed linting is required to tell
those shapes apart. Without a TypeScript program the message keeps the call
form.

A callback can also be replaced by a direct executor call. Write the SQL as an
argument of the executor (or of a `const` alias of an imported executor):

```ts
read("SELECT id FROM orders WHERE account_id = $1");
const exec = read;
exec("SELECT id FROM orders WHERE account_id = $1");
(flag ? read : write)("SELECT id FROM orders WHERE account_id = $1");
```

`flag ? read : write`, `tx.query(statement)` on a proven receiver, `read.call` / `read.apply`,
extra or missing arguments, rest or spread, defaulted parameters, `await`,
`async`, generators, type assertions, and extra statements are still reported.
The message names the direct call and says why that adapter cannot be rewritten.

A callback that does not forward the selector is left alone. That includes a
shadowed executor name, an unrelated object, a different arity that never
passes the parameter, and a transforming call such as `read(normalize(statement))`.

## Suppression

ESLint directives and `no-mistakes` directives both work. A directive for a
different rule does not. Text inside a string is not a directive.

```ts
// eslint-disable-next-line no-mistakes/postgres-no-executor-adapter -- compatibility adapter
run((statement) => read(statement), account);

// no-mistakes-disable-next-line postgres-no-executor-adapter -- reviewed forwarder
run((statement) => read(statement), account);
```

`no-mistakes-disable-line` applies to the same line as the adapter, and
`no-mistakes-disable-file` applies to the whole file when it is the first
comment.
