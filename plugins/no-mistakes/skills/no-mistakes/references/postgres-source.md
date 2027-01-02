# Parse PostgreSQL source without a repository

Use `await postgresTableInventory([{ fileName, sql }])` for explicit top-level
CREATE TABLE declarations before replay. Each input returns `fileName`,
`tables` and `diagnostics`. Inspect each table’s `span` and `columns` (including
`span`, `dataType`, `default` and `generated`). A null column span means that
the exact location is unknown. Preserve diagnostics when counting tables.
For policies use [postgres-table-shape](rules/postgres-table-shape.md) with
`mode: source`.

Use `drop.names` for every domain named by DROP DOMAIN and `drop.table`
for the table protected by a dropped policy. View check options, materialized
view storage and function attributes without a dedicated field remain in
`statement.sql`. An `other` statement records syntax and location only.
Check `diagnostics` per source before treating a batch as complete.

For a query stored next to its TypeScript module, use repository `check`
with a configured executor. Keep the load in the module that calls it.

```ts
import { readFileSync } from 'node:fs';
import { query } from '@example/db';

const orders = readFileSync(new URL('./orders.sql', import.meta.url), 'utf8');
export function ordersFor(userId: string) {
  return query(orders, [userId]);
}
```

Use a named import from `node:fs` or `fs`, a literal sibling path, and
`'utf8'` or `'utf-8'`. Keep the annotation and positional parameters such as
`$1` in the SQL file. You don't need `sqlInclude` to follow this read.

For executed TypeScript SQL, use `check` with configured
`postgres-require-query-annotation` instead. At default `effort: max`, it traces straight-line local/imported
helpers and callback forwarding, and reports unknown leading SQL by default.
Inspect unanalyzable findings before using `unanalyzable: ignore` (or its
legacy alias `unanalyzableSql: ignore`); a static
leading `/* name */` can establish the annotation even when later appends are opaque.

At `effort: low`, annotation checking skips the annotation evaluator. It proves
literal heads at the executor call or in one local const, trusted
`sql-template-strings` append prefixes, finite all-named conditional arms,
and fixed-return helpers (including total finite returns and one safe returned tagged local) in the same
file or through one direct source import. See the
[bounded syntax shapes](docs/postgres-query-annotation/low-effort.md).
Low also accepts a literal string `const` name inside the first comment and a
closed `as const` literal table member passed directly to an executor. Table
writes, aliases, exports, and dynamic reads keep the unanalyzable policy.
An exact top-level namespace destructure can follow a unique explicit source
barrel export to that helper; dynamic keys and ambiguous exports abstain.
A helper may return one trusted local builder even when captured closures only
append suffixes; every reference must be a discarded append, proven append-only
effect, or direct return from that helper.
Low also proves a first ordinary comment name from up to 16 direct string
tuples in a `for-of` loop, a plain ternary of two string literals, a
synchronous `for (const name of ['one', 'two'])`, or a closed set of direct
literal calls through one local select closure into a same-file helper. An
unresolved import anywhere in the file leaves the ternary and string-list
forms under `unanalyzable`. Unknown names and tagged
bind interpolation remain unanalyzable.
Other helper, alias, and mutation shapes use
`unanalyzable: report | advise | ignore`. `trustedSqlTags` is deprecated and
ignored for this rule at low effort.
Captured local trusted builders retain their named prefix when every use of the
same binding is a discarded append, configured executor read, or proven local
append-only effect. Closure order does not establish complete SQL.
Discarded helper calls may compose through exact same-file append-only helpers
for at most four local edges. A longer chain leaves that helper effect unresolved,
so the builder head is unresolved and reported under `unanalyzable`.
A returned parameter append chain qualifies only when its caller discards the
result. Used aliases and nested captures stay unanalyzable.

For JSON stdin, use [postgres parse-sql](docs/cli/postgres-parse-sql.md).
### Check selected SQL variants

Call `await postgresRequireMatches({ inputs, requireMatches })` with ordered
`{ fileName, sql }` inputs. The name is an opaque identity, so give each
variant its own name. No file is opened. Use the same nonempty list of
`{ sourceTable, sourceColumn, table, column }` pairs as the rule.
Select variants by `sqlOutputs.condition` before calling. Keep incomplete
outputs unproven even when a recovered prefix would pass.

Read `status` for each result. Each parsed statement is judged individually.
Only `valid` proves one or more protected reads and every required match.
`noProtectedReads` means every statement is either provably non-reading (such
as `SET`, `COPY ... FROM`, or non-executing `EXPLAIN`) or a projected query
with zero protected reads. `violation` includes the line and check for each
missing match. `incomplete` includes the reason in `incompleteReasons`.
`no-statement` applies only when no statement is parsed. Unprojected statements
that can read a protected table (`COPY <table> TO`, `EXECUTE`, `CALL`, `DO`, or
unknown `EXPLAIN` options) record `incomplete-query` even when other statements
are present. Inspect `incompleteReasons` even on violations. Counts can be
partial when a statement cannot be analyzed. `protectedReads` counts distinct
read sites and `matchedReads` counts sites satisfying every applicable pair.

Use the async Node `parsePostgresSql({ sql, fileName })` export for migration
text and schema-authoring facts. Pass an array for a source batch. It needs no
root, database, catalog, invocation lock, or raw AST traversal.

To evaluate `postgres-idempotent-insert` replay safety over caller-supplied SQL
without repository files, database connections, or executing SQL, call async
`postgresIdempotentInsert({ inputs, catalog, replaySafeTriggerFunctions, triggerWrittenColumns })`
with ordered `{ fileName, sql }` inputs and a `PostgresCompleteCatalogInput` (`formatVersion: 2`,
`coverage: "complete"`). A generated `PostgresCompleteCatalog` satisfies that input type.
It runs the same rule engine and returns `{ findings, advisories, diagnostics }`,
including explicit `PostgresIdempotentInsertDiagnostic` entries when SQL cannot be parsed.

Inspect `diagnostics` and each view's `dependenciesComplete` before treating
the facts as a complete dependency inventory. Dollar-quoted, standard single-quoted, and `E` escape-string DO blocks
expose nested source occurrences and original body spans; inspect each block's
`complete`, `bodyEncoding`, `occurrences`, and `diagnostics`, and never treat its statements as guaranteed
execution. Each statement parsed from a `doBlock` body (including inside `conditional` branches and nested wrappers) exposes `decodedBody` (`{ span, sql }`) with its text and span in the decoded enclosing PL/pgSQL body; `decodedBody` is absent on top-level statements and on `literalExecute.statements` (which already use `execute.decodedSql` coordinates). `occurrences` distinguish `utility` (`CREATE TYPE`), `controlFlow`
(`IF`/`RAISE` with no DML), nested `dml` (`INSERT`/`UPDATE`/`DELETE`/`MERGE`
inside `IF` or `LOOP`), `dynamicExecute`, and `unknown`. A `dml` entry is
visible source text, not an executed statement. `dynamicExecute` is `EXECUTE`
of a non-literal command (`format`, an identifier, or concatenation that is
not wholly literal) and keeps `complete` false. Wholly literal `EXECUTE` is
classified from the decoded command. A recognized command, including a parsed
`SELECT`, is `dml`, `utility`, or `controlFlow`. A decoded script that
executes a non-literal command, such as `EXECUTE 'EXECUTE command'`, stays
`dynamicExecute`. A decoded
command that does not classify is `unknown`, including an empty command
(`EXECUTE ''`) and an invalid `U&` literal. In a `FOR ... IN` query header,
`public.execute(...)` is `dynamicExecute`. In statement position, such as
`PERFORM public.execute()`, the statement is `unknown`.
IF/ELSIF/ELSE branches expose typed conditions and nested statements;
inspect every branch without assuming its condition is true. PostgreSQL 18 virtual generated columns retain their declared or
default storage. Unrecognized procedural forms remain explicit. UTF-8 offsets are zero-based; Unicode line/columns are one-based,
with exclusive span ends. See [the source API](docs/postgres-source-api.md)
for exported types, structural index identity, and grammar boundaries.
For PL/pgSQL `EXECUTE`, distinguish a source occurrence from a typed
statement. Inspect the containing block's `complete` and `diagnostics`
fields before relying on the recovered facts. See
[literal EXECUTE placement](docs/postgres-source-api.md#literal-execute-placement)
for the projection and completeness rules, including `INTO`, loops, and
`CASE` arms.

Dollar-quoted (`bodyEncoding: "dollarQuoted"`), standard single-quoted
(`singleQuoted`, doubled quotes), PostgreSQL `E` escape strings
(`escapedString`), and wholly literal `||` concatenations (`concatenated`)
are the projected literal forms. The quoted forms are decoded by the
prepared tokenizer and parsed through the same SQL fact pipeline.
The enclosing statement and `literalSpan` retain original source coordinates;
`decodedSql` owns nested command statement, expression, and diagnostic coordinates.
Children preserve order and typed facts (including INSERT), without exposing an
AST or implying execution. Inspect `complete` and diagnostics: malformed nested
SQL remains diagnostic. Wholly literal `||` concatenations use the same nested
pipeline and expose `bodyEncoding: "concatenated"`; `literalSpan` covers the full
command expression. `using` retains ordered parameter expressions and their
original source spans, without resolving runtime values; `$1` and other command
placeholders remain typed parameters.
An unquoted `INTO` ends the command operand the same way `USING` does. The
occurrence is classified from the decoded command. `INTO` adds no diagnostic
of its own. Completeness still follows occurrence recognition, diagnostics,
and statement checks.
This adds no SQL execution or
replay policy. `parsePostgresSql` retains its asynchronous single/batch API.

INSERT assignment `complete` describes represented syntax independently of
`provenance`. Function expressions such as `COALESCE(t.v, EXCLUDED.v)` expose
`derived` provenance and complete syntax. Unresolved column lineage does not
itself imply unsupported syntax; inspect diagnostics for incomplete projections.
Unary roots expose a typed `expression` operand, including signed literals;
unsupported operand projections remain incomplete. These facts do not establish
SQL execution or replay safety.

Expression roots distinguish `nullTest` (`negated` for IS NOT NULL),
`distinctness` (`negated` for IS NOT DISTINCT FROM), `parameter` (`placeholder`,
including `$1`), and `typedLiteral` (`dataType`, decoded string `value`, rendered
`sql`). Recursive children retain `nullOperand` and ordered `distinctLeft` /
`distinctRight` operands under operators, calls, CASE, and wrappers. Temporal
literals retain their type, precision, timezone qualifier, and value: `now`,
`today`, and `epoch` are syntax facts, without a volatility or replay policy.
`childrenComplete` describes represented syntax independently of source spans.
AND/OR trees, null tests, and qualified casts are complete when every operand is
represented. A null span still means that its exact source boundary is unknown;
it does not erase complete structure. Unsupported expressions, omitted children,
and depth limits remain explicitly incomplete and callers must fail closed.
Ordinary `literal` roots also expose `value: PostgresSqlLiteralValue`,
distinguishing SQL null, string, number, and boolean values. Number values retain their decimal spelling as
strings; quoted and escaped string values use the parser-decoded contents.
Unclassified values expose `other` with SQL rather than guessed semantics.

Expression `children` preserve immediate operand order and role, then recurse;
check `childrenComplete` before relying on the whole expression tree. Explicit
INSERT columns expose positional `columnSources` across VALUES rows and query
branches. Unsupported source shapes carry a reason and do not produce partial
maps. Spans can be null where the prepared tokens cannot prove complete wrapper
boundaries.

`CREATE INDEX ... ON ONLY relation` is represented by `index.only: true`;
quoted or expression-level `ONLY` identifiers remain part of their relation,
key, or predicate facts.

For [table and index DDL](docs/postgres-source-api.md#table-and-index-ddl),
read each `alterTable.operations` entry in order. Keep `other.sql` for actions
such as column statistics changes. For temporal keys and selective foreign-key
deletes, slice the original SQL using the constraint span to recover
`WITHOUT OVERLAPS`, `PERIOD` or the action's column list. Check for a null
span before slicing. Compare `index.structuralIdentity` for parameterized
operator classes. Unquoted `siglen` and `SIGLEN` compare equally, while
quoted names and literal case can change the identity.

Expression conflict arbiters expose an ordered `target.expressions` list.
Subscripted assignments expose `target.base`, ordered `target.subscripts`, and
source spans while preserving base names in `columns` and RHS provenance. Use
these as syntax facts; do not infer catalog index matches or replay safety.

Arbiter `operatorClasses` aligns with `target.expressions` when a class is
specified. Mixed array/composite targets retain ordered `target.indirection`
steps, while nested call and argument spans include their closing delimiters.

The extended conflict grammar applies to prepared outer INSERT clauses, including
EXPLAIN/PREPARE wrappers. A column-target `WHERE` inside a data-modifying CTE
INSERT is projected, including `DO NOTHING`, `DO UPDATE`, and `RETURNING`, and
the same predicate is kept when that CTE is the child of an EXPLAIN or PREPARE
wrapper.
Expression arbiters and subscripted assignments inside data-modifying CTE
INSERTs still diagnose through the upstream grammar; neighboring statements
remain available. Exact closing-delimiter spans apply
to the prepared conflict arbiters, assignment targets/RHS, and target/action
predicates; AST-only nested conditional/CTE projections retain existing span limits.
Operator classes expose optional ordered typed `parameters` (name and value),
including their full class source span. Leading composite fields enter the
ordered assignment indirection after its base column.

Use `PostgresSqlConstraint.span` to locate CREATE inline/table constraints and
ALTER ADD COLUMN inline constraints or ADD CONSTRAINT in their owning source.
Named ranges include `CONSTRAINT`;
ALTER ranges exclude `ADD` and include `NOT VALID`. Coordinates refer to original
SQL, or `decodedSql` for literal EXECUTE children. A null span means the token
boundary is unavailable; do not guess offsets from formatted `constraint.sql`.

Use trigger `eventFacts` for event kinds and ordered `updateColumns`; `updateOf`
distinguishes restricted from unrestricted UPDATE. Compare cast
`dataTypeFacts.name.parts` or `builtin` rather than parsing `dataType` display
text. Literal EXECUTE `using` expressions are source syntax, never resolved
runtime parameters. Require `childrenComplete` for represented structure and
check nullable spans separately before relying on exact source boundaries.

Scalar array `ANY`/`ALL` comparisons appear in `query.quantifiedComparisons`,
in traversal order, with `scopeId`, `clause`, `joinId`, operator, `quantifier`
(`any` or `all`), predicate context, nullable source span, and typed `left`/`right`
expressions. `complete` requires a supported scalar comparison operator
(`=`, `<>`, `<`, `<=`, `>`, `>=`) and completely represented operands. Columns,
literals (including signed numbers), bind parameters, parentheses, casts, and array literals are supported;
array expressions expose ordered `arrayElement` children. Row operands, subqueries,
arithmetic or unknown function operands, `SOME`, and unsupported operators remain incomplete
with query diagnostics. Quantified equality does not add an ordinary equality
fact or evaluate array contents. An otherwise supported `INSERT ... SELECT`
with `x = ANY(t.aliases)` can therefore be complete.

When counting or selecting rules in `check`, use `row.affectedRules ?? [row.rule]`
for both blocking and advisory rows. An unreadable executor call has one grouped
row per cause and severity. Its `querySpan` separates calls on the same line.
Grouped rows omit `target`. Use `--include-sql-verdicts` for each application's
subchecks and see [SQL verdicts](docs/postgres-sql-verdicts.md) for other residual advice.

For `postgres-no-unbounded-sql-identifier`, [low effort](rules/postgres-no-unbounded-sql-identifier.md#effort) checks direct SQL literals and templates, one lexical const, and bounded helpers that forward SQL, a configured executor, or executor options. Keep relations literal and bind external values. Unsupported shapes follow `report`, `advise`, or `ignore`. Direct global `process.env` relation inputs remain violations.

At max effort, configure `identifierValidators: [{module: "@example/sql-identifiers", name: "assertIdentifier", argument: 0}]` for a trusted throwing helper enforcing an allow-list or identifier grammar plus length limit. A completed call proves the argument at later uses and its returned value, including `const table = assertIdentifier(input)`. The body is not inspected. Module identity matches either the call-site import or canonical resolved origin through named/`export *` barrels and npm re-exports. Validate each property before SQL interpolation; a schema assertion does not validate the table. Existing `finiteDomainAssertions` remains supported. Closed `includes`/`has` guards may throw or return, including guards over imported literal `as const` arrays with plain string parameters; a catalog-derived parameter type alone is not runtime validation. Static metadata-array `.find` lookups need a dominating presence guard.

Use `identifierSources: [{module: "@example/relations", name: "getRelationTableNameOrThrow"}]` for an explicit trusted scalar identifier producer when automatic proof does not cover a catalog lookup wrapper. The body is not inspected; this option proves the return, not input arguments or arbitrary object properties. Both helper lists default to empty. Omit `module` only to match an exact local callee name.

Workspace package and `export *` re-exports retain source identity, including typed catalogs filled by module-load loops and literal joins. On a complete max-effort scan, each source entry must supply a scalar identifier proof in selected SQL. A matching helper call with no SQL use, or a property read from its return, does not count. Correct or remove unused selectors reported as `unused-allow-entry` at the config item; `reportUnusedAllowEntries` controls report, advise, or ignore.

Known literal properties selected from a closed record by a cross-module helper and module constants built with closed catalog filter/map/join chains are bounded. Keep catalog fields literal and avoid mutations, escapes, or accessors. An exported UUID helper returning `` `${prefix}_${randomUUID().replaceAll("-", "")}` `` also qualifies when its sole prefix argument is literal at the caller; `await` preserves the name through an async preparation helper. Open prefixes, fake UUID producers, mixed returns, reassignment, recursive returns, and async results used without `await` retain findings.

The default and `SQL` imports from `sql-template-strings` need no tag configuration. At max effort, their `.text` proof includes immutable module-const fragments, `.append()` chains, statement appends, and resolved synchronous helper returns with matching `.values`. This includes imported statements and factories used inside callbacks whose imported executor type is configured with `executorTypeNames`. Avoid reassignment, member writes, and unsafe aliases or escapes in both producer and consumer. Namespace escapes invalidate only statements exposed through actual exports. Copy imported fragments into a fresh `sql` builder with `.append(fragment)`. Use `trustedSqlTags` for custom tag imports. Open raw append values, opaque builders, mutation, and escape do not establish this proof.

A private ESM helper may return a guarded metadata row when every call result is an immutable `const` or a direct known-field projection. Keep all result uses on known literal fields. Any result mutation, alias, method call, helper export, or function-value escape invalidates every helper sharing that metadata source.

`postgres-no-mutable-sql-registry` also supports `effort: low`. Use it when SQL
relations are literal: the syntax tier skips cross-file mutation and call-graph
analysis. Bounded local helpers can recover static SQL at low effort. See
[the supported helper shapes](docs/postgres-facts/low-helper-recovery.md).
Imported registry relations and unsupported indirect SQL produce
an unanalyzable diagnostic under `report` (or an advisory under `advise`).
`as const` does not freeze runtime registry members. Choose `max` when the
cross-file registry path needs inspection; see the rule's Effort section.

For annotation checks, configure `sqlLiteralHelpers: [pg-copy-streams#from]` to unwrap a direct imported helper with one string or interpolation-free template literal at low and max effort. Put the SQL name comment inside the literal. Other argument shapes remain unanalyzable; unannotated static literals remain definite findings under every policy. This option is separate from deprecated `trustedSqlTags`.

Low-effort annotation checks can read `.text`/`.values` from a safe local `sql-template-strings` builder and follow one direct imported immutable string constant with a fixed literal head; re-exports and mutable values remain unresolved.
They can also follow one fresh trusted builder returned by a source-visible helper into a local `const` used only by a configured executor and discarded static appends, or through a direct `helper().append(...)` executor argument. Plain records and strings do not acquire builder trust.
An exact imported source helper may forward a fixed named head to a direct inline configured executor callback; unknown callback uses remain under the configured uncertainty policy.

Executor selection uses `executorNames` to replace the default
`[query, read, write]` list. Use `extraExecutorNames: [readPool, writePool]` to
extend it; setting both options is a configuration error. The same options
apply to rule options and `projects.<name>.postgres.executors`. Inspect `check`
configuration warnings for omitted default executors imported from the selected
module and called in scoped files. Fix the list or use `extraExecutorNames`
before interpreting a reduced finding count as resolved work. To omit names
intentionally, use `excludeExecutorNames: [query]`; it removes names after
replacement or defaults plus extras and suppresses omitted-default warnings.
Remove exclusions flagged as unused: they either are not default names or are
never imported from the selected module and called in scoped files. See
[executor selection](docs/configuration/rules.md#postgresql-executor-selection).

Use opt-in `postgres-lock-written-rows-only` to audit configured transaction
executors. Start with its default advisory checks, then set individual check
ids to `fail` after reviewing row, table, constant advisory, and autocommit
locks. The opt-in `share-lock-then-write` check reports later writes after a
shared row lock in the same known transaction. The opt-in
`redundant-prelock` check advises only when a discarded direct `SELECT 1 FROM ONLY` is
immediately followed by a conditional write with the same immutable unique key;
updates require catalog evidence, and upserts use their conflict target. It
cannot be configured to fail. The executor replacement, additive, and exclusion
options above also
apply to this rule. Configure transaction factories through `executorFactoryNames`
for `const`, `using`, and `await using` bindings, or a simple first parameter
of a direct factory callback. Use `transactionExecutorTypeNames` for imported
transaction-only parameter types. A local write proof requires a matching write
on the same parameter and in the same function. Configure
`executorOptions: [{ name: query }]`
(or `executorOptionProperties: [query]`) when a wrapper routes its transaction
through an inline options object. These property names leave bare executor
binding resolution unchanged. Local, unexported option helpers can forward
optional options and specialize literal boolean flags; unknown callers or flags
retain findings, including helpers with no resolved callers. Directly await static executor-parameter lock helpers and pass matching
executor parameters; imported helpers and re-exports reuse prepared summaries.
Hashed global advisory keys are checked, while atomic lock/write CTEs on the
same relation are accepted. A locking CTE that writes a different relation
still reports the locked relation when the transaction does not write it.
To ban advisory locks regardless of key, configure all eight PostgreSQL
advisory-lock function names under `postgres-sql-shape-policy`'s
`banned-function-call` shape; use that rule's `include`/`exclude` options to
scope paths. The names are `pg_advisory_lock`, `pg_advisory_lock_shared`,
`pg_advisory_xact_lock`, `pg_advisory_xact_lock_shared`, `pg_try_advisory_lock`,
`pg_try_advisory_lock_shared`, `pg_try_advisory_xact_lock`, and
`pg_try_advisory_xact_lock_shared`. Table locks can order later DDL in the same
transaction, including a guard-relation read between the lock and DDL.
Migration replay supplies schema relationships for DDL targets and trigger
writes. An optional catalog supplies additional evidence.
For migration-backed PostgreSQL query, index, predicate, and ordering rules,
set `postgresCatalog.sqlInclude` or the project's PostgreSQL `sqlInclude` to
the migration files. A saved catalog or `--connection-env` supplies observed
index validity and readiness. Without observed state, canonical index
ordering checks warn and skip while SQL-only lock checks continue.

Replay recognizes a dollar-quoted `DO` block with a static
`IF NOT EXISTS` catalog lookup and a single matching creation in the
branch. Blocks with local declarations or exception handlers stay conditional.
The lookup can use `SELECT 1` or `SELECT *`. For `pg_constraint`, match
`conname` and use
`conrelid = 'schema.table'::regclass` to scope the lookup to the relation in
`ALTER TABLE`. Replay can prove absence only for a relation-scoped constraint
lookup. Qualify system catalog names with `pg_catalog` when the search path
could resolve a bare name elsewhere. For schema-qualified DDL, use
`pg_class` with `relnamespace` or `information_schema.tables` for table
creation, `information_schema.columns` for column addition, and
`pg_indexes` with `schemaname`, `tablename`, and `indexname` for index
creation. If a query check says it skipped a relation because migrations
were uncertain, inspect the named relation at each reported migration
location. Check the guard names and whether the branch contains extra
actions. A catalog or live database can
supply missing evidence.

Keep `allow` reasons and `writeSets` assertions
narrow. Unknown SQL, helper execution, or transaction membership follows the
unanalyzable policy and never proves a safe lock. See
[the rule](rules/postgres-lock-written-rows-only.md)
for limits and rewrites.

For catalog column bounds, use `postgres-column-check-constraints` with
`schemaCatalogPath` and explicit column patterns, integer types, and
`require: non-negative`. It requires validated CHECK proofs for selected
columns. Adopt with `severity: advisory`; the default severity is `error`.
Exceptions name an exact `table.column` and a reason. See
the [rule contract](rules/postgres-column-check-constraints.md).

For polymorphic type/id pairs, use `postgres-polymorphic-target` with
`schemaCatalogPath` (and optional `typeSuffix` / `idSuffix`, defaulting to
`_type` / `_id`). Exceptions name an exact `table.column` and a reason. See
the [rule contract](rules/postgres-polymorphic-target.md).

For relational storage, use `postgres-relational-storage` with
`schemaCatalogPath`. It reports unknown types, `uuid[]` columns, UUID and
encoded-id columns without a foreign key, `json` / `jsonb` columns that have not been reviewed,
and stale `opaqueIds`, `opaqueJson`, and `aliases` entries. See
the [rule contract](rules/postgres-relational-storage.md).

For schema review, select migrations with `sqlInclude` for
`postgres-materialized-view-shape`, `postgres-duplicate-function-body`, and
`postgres-column-requires-trigger`. The shared application `severity` defaults to `error`;
set `severity: advisory` for non-failing findings. It checks for missing
concurrent-refresh unique indexes, additional read indexes
(`minAdditionalIndexes`, default `1`), and unbounded
base-table reads in materialized-view definitions. Configure `windowFunctions`
for key-window predicates or use a plain indexed range; reserve
`allowBaseTables: [{table, reason}]` for bounded-size tables. Run
`no-mistakes check --root <repo> --format json` and inspect `rules` or
`advisories` according to the configured severity. See
the [rule contract](rules/postgres-materialized-view-shape.md).

For independent candidate pools, configure
`postgres-bounded-statements.options.materializedBodies`: `ignore` (default),
`advise` / `require-bound` for advisory diagnostics, or `report` for findings.
An outer LIMIT does not prove a MATERIALIZED CTE or subquery body bounded.
Use a body-local LIMIT or primary/unique/`columnBounds` key predicate.
Existence and scalar subquery probes are excluded from pool diagnostics.
Unbounded uncorrelated scalar reads remain ordinary findings with every policy.
Keep IN, array and derived pools bounded. An already materialized pool is reported at its source;
only new unbounded scans add a consumer diagnostic.

A page size or other limit the schema cannot show is a line comment on the
statement, or on the line immediately above its outer SQL keyword:
`-- no-mistakes-bound postgres-bounded-statements rows<=100: caller passes one page of ids`.
The comment needs a positive `rows<=N` limit and a non-empty justification. It
suppresses only this rule for that one statement. A line with more than one
checked statement is ambiguous and clears none of them. Other rules still run,
and unanalyzable SQL stays reported. Accepted declarations appear in check JSON
as `acceptedBounds` (`rule`, `file`, `line`, `rows`, `justification`) and do not
fail the check. A disable directive that covers the declaration or the statement
omits that entry. A missing limit, `rows<=0`, a missing justification, or a
declaration on an already bounded statement is a finding. See
[declared statement bounds](rules/postgres-bounded-statements.md#declared-statement-bounds).

`postgres-bounded-statements.options.maxDomainRows` accepts a unique-key lookup
whose free columns each have a proven finite domain when the product of those
domains is at most the cap. Leave it unset to keep the current findings. A
domain is a validated integer check, a non-null enum, a non-null boolean, or a
closed inclusive `YYYY-MM-DD` literal range on the column's visible name,
including a positional alias. Month and day must be digits. A qualifier counts
only when it names that same item (`r.n`, not `other.n`). A catalog check may qualify the physical column
with its table, with the catalog schema and table, or with the schema already
on the catalog key. A quoted name that contains a dot stays one identifier:
`"audit.log".slot` matches the table `"audit.log"` and does not match the two
identifiers `audit` and `log`. An enum domain is that
enum's current label count. `smallint` and `integer` widths are not domains.
An accepted product is silent. A product above the cap stays a finding and
names that product, including a materialized-body finding. The proof skips a statement an allow entry or another
bound already accepts. An allow entry the proof replaces entirely is reported
once, on that entry in the rules file.

### Runtime-generated tables

Declare generated tables in `postgresCatalog.runtimeTables` and include the
migration that defines their parent or template. `postgres-explicit-columns`
uses the template's column count. For `postgres-required-predicates`, set
`relations[].table` to the generated name and `requireColumns` to its required
columns. The check resolves aliases and join ownership using the template's
column order without copying its partition key. For positional JSON inserts,
`postgres-json-relation-ids` uses template ordinals to identify target columns. `postgres-no-transformed-uuid-predicates`
uses its column types. Missing index evidence on a generated table is reported
by default: the common `unanalyzable` policy defaults to `report` (equivalent
to `unanalyzableSql: fail`), while `advise` and `ignore` are non-failing
options.

```yaml
postgresCatalog:
  sqlInclude: [db/migrations/**/*.sql]
  runtimeTables:
    - pattern: 'public\.events_[0-9]{6}'
      template: public.events
```

Config loading rejects empty or malformed patterns and invalid table names.
The error identifies the declaration index and field.

Each `pattern` is a Rust regular expression matched against the entire
normalized SQL relation name. Use qualified references such as
`public.events_202601` with a qualified pattern. The `template` names the
parent or template table whose columns the generated tables share. A runtime
reference needs exactly one matching declaration and a complete template
column inventory. Unresolved references follow the rule's configured
`unanalyzable` policy.

## Declare schema objects created outside migrations

Add a checked-in SQL declaration file to `sqlInclude` when runtime code creates
domains, enum types, functions, or comments. Put each declaration where the
migration order would create the object. Types must appear before columns that
use them, and comments must follow the objects they describe.

Replay sorts relative directories lexically, regardless of glob order. Within
a directory, the first number in each filename sets the order when both
names contain a version number. Ties and unversioned comparisons use filename
order. When a directory mixes both kinds, the two orders can conflict: with
`h264_videos.sql`, `orders.sql` and `s3_uploads.sql`, 3 comes before 264, but
both names around `orders` say otherwise. Replay then takes the files in
filename order and moves each one back while it belongs before its neighbour,
so these three keep their filename order. Number every file to control the
order.

For example, put a type in `db/declarations/01_types.sql`, its table in
`db/migrations/2_accounts.sql`, and the table comment in
`db/migrations/10_comments.sql`. A comment in `db/declarations/99_comments.sql`
would run before the table exists.

```yaml
postgresCatalog:
  sqlInclude: [db/declarations/*.sql, db/migrations/*.sql]
```

For example, `db/declarations/01_account_types.sql` can contain:

```sql
CREATE DOMAIN public.account_id AS uuid;
CREATE TYPE public.account_state AS ENUM ('open', 'closed');
```

Replay parses these files as migration SQL. It also recovers supported DDL from
unconditional statements and static `EXECUTE` in PL/pgSQL `DO` blocks. Keep
declarations in sync with the code that installs the objects. Use the domain's
own name in any rule that matches PostgreSQL type names.

When replay cannot resolve a column type, the affected checks report a warning
and skip the decisions that need that type. A catalog supplement can supply
the missing type. Trigger-body counts likewise require enough evidence to
resolve the trigger functions.

## Trace SQL outputs in supplied TS/JS

Call `await extractExecutedPostgresSql({ sources, importSpecifier, executorNames,
trustedSqlTags, sqlOutputs: { helpers } })`. Use the executor module for
`importSpecifier` and its export names for `executorNames`. Both
`trustedSqlTags` and `helpers` take arrays of `{ module, name }` with the original
export name before local aliasing. Use `sqlOutputs: {}` for trusted templates
without helper matching. Empty helper names and modules are invalid.

Read `report.sqlOutputs` for `returned`, `exported`, `pushed`, `appended` and `executed`
facts. Slice the UTF-8 source bytes from `start` to `end` (exclusive) for the
value expression or executor call. Check `helpers` for contributing imports
and `complete` before using `sqlText`. Inspect `incompleteReason` for unresolved
composition. Keep using `report.statements` for execution alone.

An `appended` span covers the argument contributed to a caller's
`SQLStatement` parameter. Its completeness describes the argument alone.
Reading `q.text` directly or inside a template snapshots possible helpers
without proving completeness.

Treat helpers on an unresolved fact as possible contributors. Branches join
their alternatives, including the unchanged value when an assignment can be
skipped. An uncalled nested function cannot overwrite the enclosing binding.
Inline `forEach` callbacks can run zero times. Appends follow builder aliases.
Named exports read the binding at module exit. A default expression captures
its value at the export and can still receive later appends.

Tagged executors inspect interpolation holes. Helper matching includes static
namespace members. Conditional and logical alternatives, addition, await,
template holes and arguments of opaque wrappers can give incomplete facts.
Only the last expression of a sequence supplies its value. Tracing is local
and bounded to 32 levels. Computed member names, arbitrary object properties
and calls through other functions can hide contributions. A missing fact
does not prove absence, and an incomplete fact can lack helper identities.

For a conditional append, match the executed output's optional `condition`
by `parameter` and `declarationStart` (the identifier's UTF-8 byte offset in
`fileName`). For a filter required when the flag is true, check it on the row
with `value === true` and its absence on `value === false`; swap the values for
the inverse requirement. Treat missing evidence as unknown. Keep
checking `complete` and `incompleteReason` independently.

This proof covers a direct `if (flag)` or `if (!flag)` on a stable, required
`boolean` parameter of the enclosing function, including `else` and a later
unconditional append. It needs two distinct texts with opposite values.
Reassignment, shadowing, default or destructured parameters, multiple decisions
and merged paths can leave the field absent.
