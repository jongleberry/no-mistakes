<!-- Copied from docs/node-api/postgres-extraction.md by scripts/skill-references.cjs. Edit the source, then run `node scripts/skill-references.cjs --write`. -->

# PostgreSQL executor extraction

Parameterized SQL values use one `$N` sequence, including numeric and string
constants and value holes in appended helper fragments. Unresolved identifier
holes retain `sql_placeholder_N`. Generated bind provenance still distinguishes
an unknown bound value from an opaque SQL fragment; it does not prevent exact
rule evidence for a reconstructed statement.

Both extraction modes preserve the annotation, SQL and access of a local
builder's query through `const { query: q } = selectIds(n)` and
`selectIds(n).query`. The builder must return a fresh object with a proven
data property. In `return { query, values: makeValues(id) }`, the query
remains readable even when the values are unknown. Reading `values` as SQL
still leaves that executor unresolved. Import resolution can also follow a supplied module's builder
or an awaited result. A getter, computed key, possible spread override or
intervening write leaves the query unknown.

Destructuring an opaque result, such as `const { rows } = await read(...)`,
keeps the bound names unknown. It does not by itself invalidate a saved
query. The call still has its own effects, including any possible mutation
when a builder is passed to an unknown function.

PostgreSQL rules invoked through `check()` or an `analyzeProject()` check query
use the same explicit executor configuration as the CLI. Set `importSpecifier`,
`executorNames`, or `extraExecutorNames` in the rule options to select embedded
executor calls. Omitting all three is a configuration error. A non-empty
`executorNames` list replaces `[query, read, write]`. An empty `executorNames`
list with an `importSpecifier` still selects those defaults. `extraExecutorNames`
extends the defaults, including an empty list and no `importSpecifier`. Setting
both name lists is an error. Set `executorNames: []` without a module to select
no executor calls. `executorFactoryNames` and
`executorTypeNames` additionally select block- or function-scoped executors from
factory results and executor-typed parameters, imported from `importSpecifier`,
a subpath of it, or a relative path that resolves into that package. `trustedSqlTags` (default empty) opts in to named imports of
`name` from `module`, or a subpath of `module`, as parameterized SQL tags. A
renamed local binding is trusted. A default import is not, and a shadowed or
rebound local fails closed. Rust rules also accept `reportUnmatchedExecutorNames: true` to report
configured names no scanned file imports; it appears in `check()` results like any
other finding.

Moving a fixed query into a sibling `.sql` file can preserve the connection
between the statement and its executor. The CLI and Node `check()` can recover
the text when the same module loads it into a top-level `const` using
`readFileSync(new URL('./orders.sql', import.meta.url), 'utf8')` and passes
that constant to a configured executor. A computed filename leaves the
statement unknown. The source-only `extractExecutedPostgresSql()` API
does not read files from disk.

Low-effort `check()` and `analyzeProject()` checks can replay configured factory
initializers before local SQL-builder appends, including bind-only VALUES-list
loops. Factory argument effects remain checked; opaque arguments and escaping
SQL or executor values retain uncertainty. See
[bounded helper recovery](../postgres-facts/low-helper-recovery.md).

`postgres-require-query-annotation` traces straight-line SQL helpers and callback
forwarding through the same prepared project facts used by `check()` and
`analyzeProject()`. Both APIs share the requested TS/JS parse and keep resolution
and helper-evaluation memoization in memory for the duration of the request.
Its `unanalyzableSql` option defaults to `"report"`; choose
`"ignore"` explicitly to skip opaque leading SQL. Named configuration types
`PostgresRequireQueryAnnotationOptions` and `PostgresUnanalyzableSql` are exported
from the package. Findings retain the executor's source location. See the
[annotation rule](../../rules/postgres-require-query-annotation.md).

`extractExecutedPostgresSql({ sources, importSpecifier })` analyzes supplied
TypeScript/JavaScript text through the same executor and embedded SQL extractor.
Each source is `{ fileName, source }`; optional `executorNames`,
`executorFactoryNames`, `executorTypeNames`, and `trustedSqlTags` select the same
bindings as the annotation rule. Immutable `const` aliases and conditional callees
are recognized when every alternative is a configured imported executor or a
previously initialized immutable alias. Shadowed names, mutable aliases, and
unproven alternatives do not establish an executor binding. This does not infer
read-only SQL. It returns one record per executor call or
recoverable conditional alternative, in source order. Sources without a configured
executor call return an empty array, including when import-aware analysis evaluates
nested SQL-building helpers. This remains the default return shape. Records
include `fileName`, the one-based executor `line`, `annotation`, `sqlText`, `kind`, and `complete`.
An immutable local arrow or function expression that only calls a proven
executor with its parameters in the same positions is also a callable executor.
Its own call is checked; unused trailing parameters are allowed. Transformed,
reordered, and omitted arguments leave that wrapper unresolved.
With `importSpecifier`, a `.query` member requires a receiver from a configured
import, factory, type, or immutable alias; unrelated HTTP query parameters are
excluded. Explicit `executorNames: [query]` without a module selects broad
member matching.
Untruncated conditional alternatives have `kind: "composed"`. The named
`ExecutedPostgresTrustedSqlTag` type describes each `trustedSqlTags` entry.
Template interpolations appear as `sql_placeholder_N` markers and remain
`complete: false` because their runtime content is unknown. Dynamic SQL can
expose only a leading prefix or `null`; require `complete` for checks that need
the entire SQL statement. In import-aware results, `onlyValuePlaceholders` is
true only when the SQL structure is proven and the remaining holes are generated
value binds. The field does not certify read-only effects: use
[`access`](#read-or-write) to tell reads from writes, and parse the SQL to check
a statement's shape.
`annotation` is `null` for unannotated or unrecoverable SQL.
When append exploration is truncated, retained alternatives keep their SQL text
with `kind: "dynamic"`, `complete: false`, `onlyValuePlaceholders: false`, and
`incompleteReason: "sql-variants-truncated"`. This also applies to zero/one
iteration loop previews, whose remaining iterations are unproven. Enabling
`resolveImports` preserves those alternatives and their incomplete status.
An invalid TS/JS source or unknown option rejects the whole request, so a
recovered parse cannot silently report incomplete input as complete SQL.
This source-only API reads no files. By default it leaves imported SQL helpers
unresolved. Set `resolveImports: true` to evaluate imports among the supplied
sources, including effects of supported SQL-builder append helpers. Relative
imports resolve by supplied `fileName`; for aliases or package imports, pass
`resolvedImports: [{ fromFileName, specifier, toFileName }]` with exact supplied
file names. Unresolved imports, opaque helper effects, and unknown alternatives
remain dynamic rather than claiming complete SQL. Import-aware extraction is
opt-in because it performs inter-file evaluation. `complete` only describes
SQL construction; [`access`](#read-or-write) tells reads from writes. Supplied static dependencies execute before their importer;
opaque top-level effects and unscheduled async helper work make affected shared
builders unproven. Use `check()` for project-wide annotation enforcement.

### Read or write

Every record has `access`: `"read"`, `"write"`, or `"unknown"`, typed as
`ExecutedPostgresSqlAccess`. It classifies `sqlText` by its syntax, so use it
instead of matching keywords yourself. Treat `"unknown"` as possibly writing.

A parsed statement is classified from its syntax tree. Text that does not parse
is classified from the SQL tokenizer's words, so comments, strings, quoted names
and column names decide nothing.

| Statement | `access` |
| --- | --- |
| `SELECT`, `TABLE`, `VALUES`, set operations, parenthesized queries | `read` |
| `SELECT … FOR UPDATE` and other row locks | `read` |
| `WITH` whose bodies and main statement are all reads | `read` |
| `INSERT`, `UPDATE`, `DELETE`, `MERGE` | `write` |
| `SELECT … INTO`, a data-modifying `WITH` body | `write` |
| `CREATE`, `ALTER`, `DROP`, `TRUNCATE`, `GRANT`, `REVOKE`, `COMMENT` | `write` |
| `EXPLAIN` without `ANALYZE` | `read` |
| `EXPLAIN ANALYZE` | the explained statement's |
| `COPY … TO STDOUT` | `read`, or `write` when the copied query writes |
| `COPY … FROM` | `write` |
| `COPY … TO` a file or `PROGRAM` | `unknown`, or `write` when the copied query writes |
| `CALL`, `DO`, `SET`, `SHOW`, `LOCK`, transaction control, and anything else | `unknown` |
| `WITH` with an unresolved CTE list or whole body, and no visible write | `unknown` |
| An unresolved leading keyword, `sqlText: null`, or no statement | `unknown` |
| `EXPLAIN` or `COPY` text that does not parse | `unknown` |
| `WITH RECURSIVE` with a `SEARCH` or `CYCLE` clause | `unknown` |

Text with several statements is `write` if any writes, `read` only if all are
reads, and otherwise `unknown`. Incomplete text that ends with `;` is not `read`
only when more SQL can follow. Text that is missing only bound values
(`onlyValuePlaceholders`) is not affected.

A CTE list is unresolved when a placeholder stands where a CTE, its name or
`AS` belongs. A placeholder inside a body that starts with `SELECT`, `TABLE` or
`VALUES`, such as a bound value, does not change the answer.

A `SELECT` with an unresolved tail is `read`. An `INTO`, or a further statement,
inside the unresolved part cannot be seen. The classification is about syntax:
a function called by a `SELECT` can still write.

### Undeclared executor types

Use `includeDiagnostics: true` when a coverage or explain report needs to detect
member calls omitted because their imported receiver type is missing from
`executorTypeNames`:

```ts
const report = await extractExecutedPostgresSql({
  sources,
  importSpecifier: "pg",
  executorTypeNames: ["Pool"],
  includeDiagnostics: true,
});
// Check this before treating the extracted statements as complete coverage.
if (report.undeclaredExecutorTypes.length || report.unresolvedExecutorReceivers.length) {
  // For example: { type: "PoolClient", module: "pg", count: 2 }.
}
```

The result is an `ExecutedPostgresSqlReport` with `statements` and an always-present
`undeclaredExecutorTypes` array and an always-present `unresolvedExecutorReceivers`
array. The latter counts configured imported types whose member or element
receivers still lack executor proof. Its exported `UnresolvedExecutorReceiverSummary`
type has the same fields as `UndeclaredExecutorTypeSummary`: `type`,
`module`, and `count`; entries are sorted by type, then module, and count omitted
call sites rather than SQL alternatives. An empty array means no such omitted
types were found, not that every possible executor or SQL value was resolved.
These calls stay excluded from `statements`: diagnostics do not widen executor
selection or evaluate an undeclared receiver's SQL. Add the imported type name
to `executorTypeNames`. If a receiver still appears in `unresolvedExecutorReceivers`,
use a supported explicitly typed parameter, rather than assuming configuration
alone proves a complex property or array receiver:

```ts
function execute(client: PoolClient) {
  return client.query("/* widgets/list */ SELECT id FROM widgets");
}
execute(this.db);
```

This diagnostic applies to `this.db.query`, object-parameter properties such as
`ctx.db.query`, and indexed receivers such as `clients[0].query`. Check mode routes
both missing types and unresolved configured receivers through `unanalyzable`;
source extraction exposes both arrays independently of that policy.

Omitting `includeDiagnostics`, or setting it to `false`, preserves the existing
statement-array response. The generic `ExecutedPostgresSqlOptions` defaults to
that array mode; use `ExecutedPostgresSqlOptions<boolean>` for a runtime Boolean
flag, whose response is the array/report union. The diagnostics summary is
independent of a check rule's `unanalyzable` policy so downstream coverage reports
can assert that it is empty even when check findings are ignored.

Import-aware evaluation treats named private functions returned through reachable
branch arms of an exported factory as public callable entrypoints, including
nested branches and existing static array/record wrappers. It recovers the function's complete
SQL, including modifying appends; opaque returned expressions and unsupported
function bodies remain incomplete. Literal Boolean and integer conditions exclude
discarded return arms; unsupported branch bindings and lexical shadows stay
conservative. Returning a function does not prove a read.

Import-aware evaluation follows helper `if`/early-return paths and finite array
`map`, `join`, `push`, and `forEach` operations, including conditional CTE assembly
and append helpers. Literal booleans stringify as JavaScript `true` and `false`
in finite joins, plain templates, and string concatenation; for example,
`'SELECT ' + [true, false].join(', ')` recovers `SELECT true, false`.
Trusted SQL-tag interpolations remain generated value binds, while unknown
values and object coercions remain incomplete. It recovers whole statements,
with the same 16-alternative limit as embedded SQL extraction. One unknown
structural alternative or a limit overflow makes the entire executor site
incomplete; a favorable read alternative cannot certify the others. Group alternatives by `fileName` and `line`, and
treat the site as read-only only when every alternative is `complete` or
`onlyValuePlaceholders` and its [`access`](#read-or-write) is `read`. Parse the statements to check their shape. SQL
construction alone never proves a read.
Conditional array cardinality stays unknown across slot writes; collection
projection cannot use internal shape metadata to skip possible callback effects.
Array intrinsic projections remain incomplete when a supplied source exposes
`Array.prototype`, an `Array` constructor reference, instance `constructor`,
`__proto__`, or `getPrototypeOf`, including computed access, aliases, and read-only
exposure;
this conservative guard cannot prove that an exposed prototype stays pristine.
Any static or literal computed member named `Array` counts as exposure, including
local namespaces, so aliases of standard global objects cannot bypass the guard.
Opaque effects also make later intrinsic projections incomplete, including
unmodeled calls, accessors, constructors, tags, setters, and deletion/coercion
hooks. This uncertainty stays within each execution;
independent entrypoints and immutable strings computed before the effect retain
their existing results.
Opaque executor receiver or callee effects also make the site incomplete,
including optional calls. Ordinary optional calls retain their existing literal
SQL results, and annotation-only analysis retains its existing behavior.
Opaque operand effects remain authoritative across indexed writes and binary or
returned failures; discarding a failed value cannot restore an earlier SQL proof.
An append observes supported mutations to its captured builder receiver while
evaluating the tail, preserving the receiver's identity rather than an old prefix.
Operand effects apply from left to right before later nested executor calls.
An earlier read retains its result when an opaque effect occurs afterward.
Opaque callback discovery also visits live modeled array slots, including nested
arrays and aliases. Cycles share the existing callback budget, and slots marked
definitely deleted are excluded. Traversal retains conservative captured SQL
proofs: an opaque callback cannot restore `complete` or `onlyValuePlaceholders`
after a potentially modifying effect. Observed callback effects can discard an
earlier recovered fragment and report `unresolved-value-or-effect`.

`incompleteReason` is additive evaluator metadata: `null` for complete statements
or proven generated value binds, otherwise a blocker such as `variant-limit`,
`unbounded-collection-shape`, `opaque-spread`, `unknown-collection-callback`, or
`opaque-builder-effect`. Unbounded runtime collections are not sampled as empty
or one element, and unknown callbacks, getters, spread shapes, unsupported block
bindings, and unscheduled helper effects remain unclassified. This analysis
requires no trusted fragment declarations and does not rewrite application SQL.
Literal CommonJS `require` calls and awaited dynamic imports evaluate supplied
targets at their expression position; a target that cannot be resolved leaves
shared builder SQL unproven. Getter-capable member reads likewise prevent a
later executor from certifying a builder they could have changed.
A dynamic import without `await` is not executed synchronously: its scheduling is
uncertain, so later reads of affected builders remain incomplete.

`postgres-sql-shape-policy` also accepts `banned-function-call` and its
`shapeOptions.bannedFunctionCall.functions` list through the same YAML rule
configuration. Entries may be strings for an unrestricted ban or objects with
`name`, optional `clauses`, and optional `hint` for clause-specific diagnostics.
Checks consume shared SQL facts with innermost-clause context;
`parsePostgresSql()` retains its existing source-report shape. SQL batches use a
separate worker pool and do not select the global repository-analysis worker count.
See the [SQL shape policy](../../rules/postgres-sql-shape-policy.md).
Calls in executor SQL use the prepared embedded SQL facts; the existing asynchronous `check()` API handles the query, so this option adds no
Node export or declaration.

`postgres-sql-statement-policy` also supports those executor options through
`check()` and check queries. Its embedded analysis is opt-in; omitting executor
configuration preserves SQL-file-only behavior. Rule application `include` and
`exclude` scope executor files; `sqlInclude` still selects SQL files. See the
[statement policy](../../rules/postgres-sql-statement-policy.md) for test-helper DDL
and `unanalyzableSql` examples. Its `bannedStatements` accepts the `ddl` and
`transaction-control` groups and the rule's documented statement kinds;
`bannedSettings` checks configured
static PostgreSQL setting names in `SET`, `set_config()`, and database/system
`SET` statements. These options use the same asynchronous `check()` API and
rule configuration, with no additional Node export.
`planEvidence.scenarioManifests` lists `{ file, binding }` exports of static
string-literal scenario ids. Embedded `/* plan-scenario: <id> */` markers
checked that way do not need a plan directory or a JSON plan file.

[Node/N-API guide](../node-api.md)

## SQL output facts

A function can call a SQL builder and discard the result. With `sqlOutputs`,
`extractExecutedPostgresSql` reports which configured imports reach a returned
value, an exported template, a fragment pushed into a parameter collection,
a fragment appended to a SQLStatement parameter or an executor. A text
projection captures the builder's helpers at the read, including when the
text goes into another template. A helper alone cannot prove complete SQL. For example, `q.append(f()); return q` carries the configured import
behind `f` when `q` is a trusted template. In `f(); return q`, the call adds
nothing to the result. Local shadows, replaced values and pushes into unused
local arrays supply no evidence.

The report keeps executor statements and diagnostics separate from the ordered
output facts. Each fact gives the file, half-open UTF-8 byte span, output kind,
recoverable text, completeness, reason for incomplete recovery and distinct
module and export identities. An opaque imported fragment can have a known
origin even when its SQL is unknown. Partial text and generated placeholders
cannot establish a complete statement. The analysis follows local bindings
and composition in the embedded SQL walk. It makes no whole-program flow claim.
Omitting the option preserves executor-only extraction.

When paths disagree, the fact includes possible contributors and marks the
composition unresolved. Appends through aliases and later mutations of exported
builders count. Tagged executors include helpers from interpolation holes.
An incomplete fact can identify contributors even when no text is recoverable.

For a trusted template with a conditional append, two executed outputs can
differ only by a filter. The optional `condition` identifies the enclosing
function's boolean parameter by name and declaration offset, and gives its
value for that SQL text. A filter under `if (!flag)` belongs to `false`, even
when both paths later append the same ordering clause. Callers can check the
polarity without relying on output order. A shared text or uncertain decision
carries no condition. This evidence leaves incomplete fragments unresolved.
