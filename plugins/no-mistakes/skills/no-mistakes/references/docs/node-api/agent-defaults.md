<!-- Copied from docs/node-api/agent-defaults.md by scripts/skill-references.cjs. Edit the source, then run `node scripts/skill-references.cjs --write`. -->

# Agent Defaults

- Pass `root` explicitly. A relative `root` is resolved from the working
  directory, so `.`, `../repo` and an absolute path give the same result.
- Omit `tsconfig` to use automatic per-workspace resolution; pass it explicitly
  only to force one config for debugging or compatibility.
- Use `analyzeProject()` when several reports share the same root/config.
  Batch `testsPlan` and `ciTopology` in one `analyzeProject({ reports })` call
  so they share the machine-wide lock. `testsPlan()` / `testsImpact()` return
  camelCase `executionTargets` (optional `name` for Swift path-prefix groups).
  Execution targets retain normalized runner selectors in `runnerArgs`, so
  distinct Cargo `--test` targets and Swift `--filter` values remain separate
  while identical selectors can be combined.
  `includeGlob` is a `testsPlan()` option that scopes configured framework
  discovery before planning, so group accounting and execution targets contain
  only matching tests.
  `ciTopology()` reads the current filesystem for each call; pass `profile: "ci"`
  (or CLI `--profile ci`) to clear command and lock timeouts.
- Prefer structured API results over parsing human CLI output.

For PostgreSQL checks, use `check({ root, connectionEnv: "DATABASE_URL" })` to
supplement migration facts from a live database without writing a catalog file.
Use `catalogConflicts: "error"` when conflicts must fail the check; the default is
`"warn"`. `catalogConflictTreatment` defaults to `"sql"`. Inspect skip warnings
before treating an empty findings list as complete. See
[schema supplements](postgres-catalog.md#schema-supplements-for-checks).

`generatePostgresCatalog` is a runtime export. Its named public types are `PostgresCatalogOptions`, `PostgresCatalogCoverage`, `PostgresSearchPathEvidence`, `PostgresCompleteCatalog`, `PostgresOrderingCatalog` and their union `PostgresCatalog`. The overloads return `PostgresOrderingCatalog` for `coverage: "ordering"` and `PostgresCompleteCatalog` otherwise. `searchPathSchemas` opts into exact schema accessibility and relation-name evidence in `searchPathEvidence`; an omitted entry is unknown. Generate evidence with the role that executes the analyzed SQL.

For a human-readable page, pass `format: "markdown"` using `PostgresCatalogMarkdownOptions`. This overload returns a string.

`parsePostgresSql()` also returns typed `PostgresSqlQuery` scope facts for SELECT
statements, including relation and CTE visibility, join participants, conservative
predicate contexts and EXISTS correlation. See [SELECT scope facts](../postgres-source-api.md#select-scope-facts).
Read-only CTE and nested query scope spans include closing function syntax;
slice the original SQL with their half-open UTF-8 byte offsets.
An INSERT-source SELECT in a data-modifying CTE also includes closing function
syntax before the INSERT's conflict or RETURNING clause in both its source and
query scope spans.
Set-operation branch scopes slice exactly their own operand, including its
parenthesis wrapper, and exclude query-level ordering and limiting clauses.
Set-operation branch scopes within that source retain the complete SELECT text too.

`check()` applies `nextjs-redirect-destinations` to recovered static tuple maps
and template destinations, and reports incomplete extraction for partially dynamic returns.

The rule option `trackedRoutesOnly: true` restricts matching pages to the request's
Git index inventory through the same async `check()` API. Untracked pages do not
satisfy destinations; ignored-but-staged and sparse indexed pages remain eligible; the default filesystem mode is unchanged.
See [tracked route configuration](../../rules/nextjs-redirect-destinations.md#options-and-defaults).

[Node/N-API guide](../node-api.md)
