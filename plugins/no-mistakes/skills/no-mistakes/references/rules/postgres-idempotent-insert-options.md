# Idempotent insert options

`executorNames` replaces the default `[query, read, write]` list; it does not
extend it. Use `extraExecutorNames: [readPool, writePool]` to keep the defaults
and add names. Setting both options is a configuration error. When a replacement
omits a default name imported from `importSpecifier` and called in scoped files,
`check` emits a configuration warning naming the rule or project, the omitted
name, an example call site, and the fix. See
[executor selection](../docs/configuration/rules.md#postgresql-executor-selection).
`excludeExecutorNames: [query]` removes names after replacement or default-plus-extra
selection and acknowledges intentional omitted defaults. `check` warns about
exclusions that are not default names or are never imported from the selected
module and called in scoped files.

`unanalyzableSql: advise` reports non-failing residual advisories; `--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).

`include` / `exclude` select source files (empty include means all files).
`schemaCatalogPath` optionally points to a complete `no-mistakes postgres
catalog` snapshot (`coverage: "complete"`). A missing, invalid, or
ordering-only rule-level catalog is an error, never a clean result; an
inherited `projects.<name>.postgres.schemaCatalogPath` that is not a valid
complete catalog falls back to no-catalog mode. When both the catalog and
selected SQL describe a table, the complete catalog wins for table/column facts
and seeds baseline triggers ahead of positioned SQL trigger and inline table
events.
Without any `schemaCatalogPath`, table, constraint and trigger facts come from
the `postgresCatalog.sqlInclude` (or project) migrations.
`sqlInclude` defaults to `**/*.sql`. `scanEmbedded` defaults to `true`.
`checkConvergence`, `checkVolatility`, `checkArbiter`, `checkTriggers`, and
`checkGenerated` default to `true`. `replaySafeTriggerFunctions` defaults to
`[]`. `triggerWrittenColumns` maps function names to columns those functions
write (default `{}`). `unanalyzableSql` defaults to `fail` (`fail`, `ignore`, or
`advise`; other values are a configuration error).
`importSpecifier` has no default. `executorNames` defaults to `[query, read, write]` only when `importSpecifier` is configured.

### Executor configuration

Omitting `importSpecifier`, `executorNames`, and `extraExecutorNames` is a configuration error. `extraExecutorNames` alone selects `[query, read, write]` plus those extras.
Set `importSpecifier` to your database module or list `executorNames` explicitly.
Use `executorNames: []` without a module to select no executor calls and retain
SQL-file/native-SQL analysis where supported.

| Option            | Default                                                      | Behavior                                                                            |
| ----------------- | ------------------------------------------------------------ | ----------------------------------------------------------------------------------- |
| `importSpecifier` | Empty                                                        | Set to the module that originally exports the named executor.                       |
| `executorNames`   | Empty without a module; `[query, read, write]` with a module | Without a module, only explicitly listed names match named imports from any module. |
| `executorFactoryNames` | Empty | Named imports (from `importSpecifier`, a relative path that resolves into that package, or any module when it is empty) whose call result bound with `const`, `let`, `using`, or `await using` is an executor inside the declaring block. |
| `executorTypeNames` | Empty | Imported type names (`import type` or inline `type` specifiers) from `importSpecifier`, a relative path that resolves into that package, or any module when it is empty, whose annotated parameters, including optional and inline-destructured ones, are executors inside the declaring function. |
| `trustedSqlTags` | Empty | Named imports of `name` from `module`, or a subpath of `module`, are parameterized SQL tags. A renamed local binding is trusted. A default import is not. A shadowed or rebound local fails closed. The same name from another module, or a sibling prefix such as `@example/dbx`, stays untrusted. |

`executorFactoryNames` and `executorTypeNames` add scoped executors: `tx` in
`await using tx = await openTransaction()` or `run` in `run: TxExecutor` is scanned
only inside the block or function that declares it, and a same-named identifier
elsewhere is not. Matching is by configuration only, both default to empty, and
neither counts as executor selection: still set `importSpecifier`, `executorNames`, or `extraExecutorNames`.
With `importSpecifier` set, these two options also match imports from its subpaths
(`@example/db/types` for `@example/db`) but not sibling packages such as
`@example/dbx`. A relative import (`../transaction`) matches only when the resolved
file is inside the package `importSpecifier` resolves to; a same-named import outside
that package does not. If the package root cannot be determined, relative imports do
not match. For TypeScript and JavaScript, set `executorNames` to the original
export names in `importSpecifier`. Named imports follow re-exports by default,
including renames, path aliases, chains and separate import/export statements.
A local function, wrapper or unrelated export does not match. An explicit export
takes precedence over `export *`. If a star can supply the configured executor
but another source could supply the same name, the call is unanalyzable.
Use an explicit named re-export to resolve the ambiguity.

Omitting `importSpecifier`, `executorNames`, and `extraExecutorNames` is a configuration error. Set `executorNames: []` without
`importSpecifier` to explicitly skip executor calls (including `.query`).
A configured module enables `.query` only for proven executor receivers.
Explicit `executorNames: [query]` without a module enables broad member matching.
A configured module also recognizes
its transaction helpers. Native SQL and recovered SQL-builder fragments retain
their existing scopes.
