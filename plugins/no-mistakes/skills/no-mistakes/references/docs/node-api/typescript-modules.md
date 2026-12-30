<!-- Copied from docs/node-api/typescript-modules.md by scripts/skill-references.cjs. Edit the source, then run `node scripts/skill-references.cjs --write`. -->

# Selected TypeScript and JavaScript module facts

`await analyzeTypeScriptModules({ root, files: ["src/module.ts"] })` returns
`TypeScriptModulesReport`, with one `TypeScriptModuleFacts` per distinct selected
file, sorted by normalized absolute `fileName`. An explicit `root` must name an
existing directory. It reads and parses selected modules
once through the request-local source store and fact collection; it does not discover
other modules, resolve packages, or construct a dependency graph. CJS and ESM expose
the same async function, with the standard invocation controls.

Each module includes imports (default, named, namespace, side-effect, and type-only),
exports (named, local, default, star, and namespace re-exports), literal dynamic import
and global `require` loads, lexical scopes, bindings, and bound references. Import
specifier `bindingId` identifies its entry in `bindings`. `runtime` on a binding
means the declaration is syntactically a value; on a reference it marks a value
use in the established lexical projection. That projection preserves named
`arguments` bindings; it does not model the implicit invocation arguments object.
`typeOnly` distinguishes type uses, including `typeof Value` in a
type query. A value import used only in annotations has no runtime references.
Local named exports of type declarations are type-only even without an explicit
`type` modifier; source re-exports retain their syntactic flags.
An empty sourced export (`export {} from "./dep"`) retains its module request
with empty `local` and `exported` names.
`shadows` identifies the nearest enclosing same-name binding. IDs are local to a
module and are not persistent identities.

All spans are half-open **UTF-8 byte offsets** into the original source. They are not
JavaScript UTF-16 string indexes; use `Buffer.from(source).subarray(start, end)`.
String literals and templates without substitutions use the existing static import
extractor, including parenthesized TypeScript wrappers. Transparent wrappers on
`require` callees and default-export identifiers preserve their binding identity.
A default-export expression has an empty `local` name when its identifier does
not resolve to a binding in the selected file. No AST or raw source is
returned. Ambient declarations are not runtime values.
The facts do not prove that an imported value exists in another module.
Decoded literal and static-name identities retain their existing representation
across parser upgrades, including lone surrogate escapes; they are not converted
through diagnostic display text. Source spans remain offsets into the original
UTF-8 bytes.

## Calls and object literals

Pass `files: []` and `sources: [{ fileName: "draft.ts", text }]` for unsaved
buffers. Names resolve under the same root as files. A buffer replaces the disk
input with that name. Duplicate normalized buffer names reject the request.

With `sourceFacts: true`, each parsed module also returns `sourceFacts`.
Omitting the flag preserves the original report. The string-only
`staticCallProperties` query is unchanged.

- Join an identifier callee's `bindingId` to an import binding to identify a
  direct call through a local alias. Shadowed names have different IDs.
  `writes` lists resolved identifier assignments and updates. A binding ID
  identifies a declaration, without proving its value survived a write.
- `optional` is true only when the call operator itself is `?.(`, as in
  `fn?.()`. `mayBeSkipped` is true for that call and for calls that an earlier
  optional link can skip, such as `client?.send(value)` and `a?.b.c(value)`.
  This includes `build()` in `client?.send(build())`, `g()` in `fn?.(g())`
  and `key()` in `a?.[key()]`.
  `receiver()` in `receiver()?.send()` reports false because it runs before the
  check. The outer call in `(a?.b)()` reports false because parentheses end
  the chain. In `client?.on(() => build())`,
  the callback body runs only when invoked, so `build()` also reports false.
  A false value says nothing about other control flow.
- `initializerBindingId` links a direct call in a simple variable declaration
  to later identifier arguments. Wrapped initializers, destructuring and
  indirect flows have no such link. Argument indexes count syntactic slots,
  including spreads. Member expressions expose the receiver span, a binding ID
  for simple receivers and a nullable static property. Unresolved identifiers
  have null IDs. Other expressions are dynamic. No control flow or calls are
  evaluated.
- Match object arguments by span to `objects`, which also includes standalone
  literals. Read the `effective` entry for the desired key. In
  `{ ...rest, "enabled": false }` its value is `{ kind: "boolean", value: false }`.
  A string retains kind `string`. Nonliteral values and accessors are unknown.
  A later spread or unknown computed key invalidates earlier writes. Without
  an effective entry the key is unknown if `unknownKeys` is true and missing
  otherwise. This describes own properties at construction time.

Check `complete` and `diagnostics` before relying on a module. Non-literal module
loads, shadowed or indirect `require`, direct `eval`, `with`, TypeScript import-equals and legacy
export-assignment/namespace-export forms, runtime CommonJS export-object references
(including aliases, assignments, updates, and property-definition calls), and merged
declarations are explicit diagnostic gaps. Ambient modules and namespaces also
produce a gap; their nested import and export declarations are not file-level module facts. Source I/O,
unsupported source extensions, and parser/semantic errors also make the module
incomplete; any recovered facts remain available for inspection. Empty `files`
returns an empty report, without a global fallback.

<!-- cspell:ignore subarray -->

`parsePostgresSql()` preserves safely attributed constraint occurrences inside
nested conditional `DO` bodies, including original global spans, typed foreign
key references and `NOT VALID`. Incomplete procedural coverage retains localized
diagnostics alongside recovered facts. See [nested constraint source facts](../postgres-source-api.md#constraints-inside-conditional-do-bodies).

`parsePostgresSql()` also returns `block.occurrences` for PL/pgSQL `DO` bodies.
Kinds are `utility`, `controlFlow`, `dml`, `dynamicExecute`, and `unknown`.
`block.complete` requires supported static SQL to be reachable through typed
statements, including conditional branches. Utilities inside `FOR`, `WHILE`,
`FOREACH`, or bare `LOOP` currently have no typed projection and keep the block
incomplete with diagnostics at their original spans. This includes nested loops
and combinations with `IF`/`ELSE`. Occurrence classification remains additive;
recognized utilities represented as typed `other` statements retain coverage.
`CREATE TYPE` is `utility`. `IF`/`RAISE` with no DML is `controlFlow`. A loop
containing `INSERT`, `UPDATE`, `DELETE`, or `MERGE` nests a `dml` occurrence
and does not claim that statement executes. Dynamic `EXECUTE` stays
`dynamicExecute` and keeps the block incomplete. Nested literal `EXECUTE`
commands share the walker's 64-level budget and fail closed when it is exhausted.
A wholly literal `FOR ... IN EXECUTE` operand is `dml` or `utility`, including a
parsed `SELECT`. A qualified name such as `public.execute(...)` stays
`dynamicExecute` rather than static DML parsed from the argument. An IF, ELSIF, or
conditional-loop header with no condition keeps the block incomplete. That empty
header reports that the procedural condition is missing, at the header. An
opening label is one identifier; PL/pgSQL reserved words such as unquoted
`BEGIN` are not labels, while unquoted `SELECT` is allowed. Labels compare
after unquoted case folding and PostgreSQL's 63-byte UTF-8 identifier
truncation; quoted and unquoted forms can match when their stored names agree.
A closing label that does not match keeps the block incomplete and reports
`unknown` at that label, in source order. A label prefix on a wholly literal
command stays `unknown`. An opening label is omitted with the walker-only
block it names. See
[PostgreSQL source facts](../postgres-source-api.md).

`parsePostgresSql()` and its batch overload expose data-modifying CTE bodies as
`query.nestedStatements`, with named exported statement, DML assignment, MERGE
and RETURNING types. Child IDs reference the same query report; source order,
completeness and exact SQL slices are described in [PostgreSQL source facts](../postgres-source-api.md#data-modifying-ctes).

`parsePostgresSql()` exposes typed EXPLAIN/PREPARE execution wrappers and a
non-executing declaration wrapper on CREATE FUNCTION facts, including supported
SQL BEGIN ATOMIC child occurrences. See [statement wrappers](../postgres-source-api.md#statement-wrappers-and-execution-context)
for completeness, diagnostics, and ancestor execution semantics.

In supported `DO` bodies, a literal PL/pgSQL `EXECUTE` in statement position
can expose `kind: "literalExecute"` and a `PostgresSqlLiteralExecute` payload. Dollar-quoted,
standard single-quoted (doubled quotes), and PostgreSQL `E` escape strings are
decoded by the prepared tokenizer and parsed through the same SQL fact pipeline.
The enclosing statement and `literalSpan` retain original source coordinates;
`decodedSql` owns nested command statement, expression, and diagnostic coordinates.
Children preserve order and typed facts (including INSERT), without exposing an
AST or implying execution. Inspect `complete` and diagnostics: malformed nested
SQL remains diagnostic. Wholly literal `||` concatenations use the same nested
pipeline and expose `bodyEncoding: "concatenated"`; `literalSpan` covers the full
command expression. `using` retains ordered parameter expressions and their
original source spans, without resolving runtime values; `$1` and other command
placeholders remain typed parameters. An unquoted `INTO` ends the command operand the same way
`USING` does. A literal `SELECT` with `INTO` can leave a parsed block complete
when its `utility` occurrence shares the statement span. Inside a loop or
`CASE` arm, `EXECUTE` stays an occurrence. A decoded `controlFlow` command can
leave the block complete there. See
[literal EXECUTE placement](../postgres-source-api.md#literal-execute-placement)
for the projection and completeness rules.
`parsePostgresSql` retains its asynchronous single/batch API.

`parsePostgresSql()` exposes `PostgresSqlConstraint.span` for CREATE TABLE inline
and table constraints, ALTER TABLE ADD COLUMN inline constraints, and ALTER
TABLE ADD CONSTRAINT. The nullable span uses
exact source byte offsets, including comments and validation suffixes, without
changing statement locations or formatted `constraint.sql`. See
[constraint source spans](../postgres-source-api.md#constraint-source-spans) for
coordinate ownership and absence semantics.

The opt-in [`query-reached-per-item`](../../rules/query-reached-per-item.md) rule runs
through asynchronous `check()` and `analyzeProject()` check queries. Configure
effect families, transaction sinks, batch exemptions, and rollout allowlists in
the same config used by the CLI; finding and suppression shapes are unchanged.
`options.languages` adds a best-effort parser-based per-item scan for
configured non-TypeScript languages on that existing check report.

Opt-in [`postgres-no-mutable-sql-registry`](../../rules/postgres-no-mutable-sql-registry.md)
and [`postgres-no-unbounded-sql-identifier`](../../rules/postgres-no-unbounded-sql-identifier.md)
use the same async `check()` path. They borrow prepared import, value-flow, and
embedded-SQL facts plus the canonical graph; report fields are unchanged.
[`postgres-sql-fragment-escape`](../../rules/postgres-sql-fragment-escape.md) uses
that same path to report cross-file escapes of exported SQL fragments. It reads
prepared facts directly and does not change the canonical graph. A file
with an operational error, a fatal parse error, incomplete value flow, or
unreadable source is listed on `CheckReport.incomplete` when `trustedSqlTags`
is non-empty and the file passes the application's include and exclude
filters, and that gap does not drop findings from complete files. An empty
`trustedSqlTags` list produces no gaps. An absent entry is not proof that the
file was analyzed.

`parsePostgresSql()` exposes structured trigger `eventFacts`, cast
`dataTypeFacts`, and literal EXECUTE `using` expressions through the same async
single and batch APIs. The exported `PostgresSqlTriggerEvent`,
`PostgresSqlTriggerEventKind`, and `PostgresSqlExecuteEncoding` contracts preserve
display text while providing typed identifiers and command provenance. See
[structured trigger events and cast types](../postgres-source-api.md#structured-trigger-events-and-cast-types).

The configured [declared-payload-compatibility](../../rules/declared-payload-compatibility.md)
rule is available through `check()` and `analyzeProject()` check reports using
their existing asynchronous exports. `DeclaredPayloadCompatibilityOptions`,
`DeclaredPayloadContract`, and `DeclaredPayloadSchema` name the configuration
shapes. Reports retain the existing `RuleFinding` contract; unsupported schema
forms produce unproven findings.

The configured [github-actions-job-timeouts](../../rules/github-actions-job-timeouts.md)
rule, including `rejectJobAtOrAboveStepSum`, is available through the existing
async `check()` and `analyzeProject()` check reports. Configure the option in
the project rules; no additional Node export is needed.

`importers()`, `exportsOf()`, `deadExports()`, and `callSites()` return additive
collection diagnostics: `partial` and `incompleteFiles` (exported types
`QueryDiagnostics`, `QueryIncompleteFile`, and `QueryIncompleteReason`). A file
entry contains its root-relative path, a reason (`operational-error`,
`parse-error`, `component-resource-gap`, `missing-facts`, `missing-symbols`,
`computed-created-require`, `computed-import`, `unresolved-glob`, `unknown-types-version`,
`jsdoc-import` (unsupported or unresolved local JSDoc type import),
`incomplete-cjs-exports`, `build-output-imports-skipped`, `unread-include`, or
`unproven-python-receiver`), a message, and an optional one-based `line`.
Python receiver gaps use `unproven-python-receiver` and include the call's
`line`. Rust include gaps in `deadExports()` and `callSites()` use
`unread-include`. The file-level warning `component-resource-gap` omits
`line`. It covers external component `<script src>`, unsupported script
languages, component markup or script parse errors, and non-literal,
computed-key, or missing Angular resource metadata. Parser
recovery can retain known imports while marking the result partial. These
warnings cover the prepared candidate inventory, including files whose relevance
cannot be determined from failed import facts. `partial: false` only means no
recorded collection gaps, not exhaustive runtime reference resolution. A
compiler-dependent workspace declaration can have a possible type reader when
the consuming package's TypeScript version is unknown. Such a reader makes the
reverse report partial and an otherwise unused export uncertain. A zero count in a
partial report is not proof of absence. `exportsOf({ noImporters: true, ... })`
omits both fields because no reverse scan was requested. The asynchronous native
bindings and JS helpers expose the same fields as CLI JSON.

`testsAudit()` accepts `TestsAuditOptions` with exactly one of `plan`/`planJson`
and exactly one of `observations`/`observationsJson`. Import the named
`TestAuditPlanArtifact`, `TestAuditObservationsArtifact`, `TestAuditObservation`,
`TestAuditProvenance`, `TestAuditSymbol`, `TestAuditExecutionEvidence`,
`TestAuditSelectionEvidence`, and `TestAuditReport` interfaces. Inline artifacts
and results use camelCase; saved CLI artifacts use snake_case. The facade handles
both styles, including `analyzeProject({ reports: [{ type: 'testsAudit', ... }] })`.
Provenance is caller supplied and compared, not cryptographically verified. A
matching full-suite trace can expose observed misses and excess-selection
candidates; no observed misses is never a completeness proof. See the
[artifact contract and producer recipe](../cli/tests-audit.md).

[Node/N-API guide](../node-api.md)
