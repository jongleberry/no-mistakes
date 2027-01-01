<!-- Copied from docs/node-api/analysis-scope.md by scripts/skill-references.cjs. Edit the source, then run `node scripts/skill-references.cjs --write`. -->

# Analysis scope and shared facts

Each `analyzeProject()` report may use its report-specific options. Graph
reports may override `root`, `tsconfig`, and `config`; `resolveCheckDependencies`
accepts the same scope overrides, and referenced dependency report IDs are
resolved within that report's effective scope. `reactUsages` accepts
`target`, `targets`, `include`, and scope options; and `check` may override
`root`, `tsconfig`, and `config`. Lightweight queries (`importers`, `exportsOf`,
`deadExports`, `callSites`, `resolveCheck`), `fetches`, test-plan reports,
`lockfileDiff`, CI/infra/swift reports, `impactedChecks`, and
`validateMermaidMarkdown` are also valid `reports[].type` values. They inherit
the request `root`/`tsconfig`/`config` and dispatch through the dedicated Node
APIs. `callSites` shares the request's prepared argument and call facts,
including namespace calls and static lexical aliases while excluding shadowed
bindings. Its ordinary resolver scope matches the standalone query even when
companion reports use broader runner catalogs or ignored explicit roots;
equivalent call graphs are reused. A `symbols` list report paired with `check`
retains the standalone symbols result for every explicit file, including a
visible file outside configured check candidates and a file with no exports.
`effects()` retains supplier read timing for synchronous, immediately invoked
returned helpers imported directly or through re-exports. Later receiver writes
do not erase an earlier proven call; prior writes, escaping helpers, and
conflicting inputs remain conservative. CLI and async CJS/ESM APIs share this
prepared analysis.

A `stringLiterals` report adds its files to the request's one fact pass, so it
returns the same rows alone or beside other reports without a second parse. A
`staticCallProperties` report does the same.

A `sqlRelations` report adds its files to the request's one fact pass, so it
returns the same rows as `sqlRelations()`, alone or beside other reports,
without a second parse.

Queue, server and React reports read the discovered files of the scope, whichever
rules a `check` report in the batch enables. An ignored file that another report
names does not change queue and server reports; a React report can still list it
as a child or dependency.

By default and when `include` contains `props`, a single component's
`reactUsages()` result includes the direct render requests in `target.fetches`.
These match `reactAnalyze()`. Unknown timing in that component appears in
`incompleteFiles` with reason `missing-facts`. This query does not aggregate
timing gaps from rendered children. Tests-only and stories-only queries omit
both target fetches and timing gaps.

When a file does not parse, queue and server reports skip it, alone and in a
batch. `queues` names it in `diagnostics`; `queueCheck` writes a warning to
stderr and resolves with the findings it can prove. `reactAnalyze` also skips it
with a stderr warning. `reactCheck` rejects when a component needed for the
answer cannot be judged. That rejection fails the entire `analyzeProject()`
batch. Run `reactCheck` separately to keep the other results, or set
`includeDiagnostics: true` to receive `{ findings, incompleteFiles }`.

Symbol nodes and calls that another report needs do not reach the `check` rules:
when no enabled rule asks for them, `check` keeps a graph without them, and the
request builds a second graph. Some differences between `check` in a batch and
alone remain. Next to another report, it can miss findings or advisories in a file
with a syntax error, and its `warnings` and `incomplete` lists can differ. Next to
`flow`, it can also list a problem that only the graph of `flow` meets. When an
empty result must be conclusive, call `check()` on its own.

A request-level `tsconfig` or `config` applies to the reports that use it and is
ignored by the others.

`effects` also supports binding-aware
`effects.<kind>.targets` config
selectors by exact import specifier and export path; its string lists retain
spelling-based matching. The `query-reached-per-item` rule in `check()` and
`analyzeProject()` check reports honors those same binding-aware selectors,
including transitive helper calls, factory returns, and agreeing client
argument/default bindings, including qualified named-client command lists,
without matching unrelated same-named bindings.
`effects.<kind>.returnedExecutors` selects callable results of imported factories
whose implementation is opaque; both APIs honor these selectors.
`effects.<kind>.typedExecutors` selects calls through parameters with explicit
callable types imported from the configured module/export, including aliases,
namespace imports, explicit type re-exports, and static indexed property types
wrapped in `NonNullable`. Both APIs also preserve returned-executor metadata in
statically invoked async callbacks and select nullish choices when every alternative
matches the selected effect family/category. `effects.<kind>.returnedMembers`
selects exact member calls on receivers returned by configured imported factory
paths. Both selectors share prepared call provenance across asynchronous
`effects()`, `check()`, and `analyzeProject()` reports; categories and selector
paths are reflected in effects query results. Returned-member callees display
as the factory path plus `().member` (for example,
`writePool.connect().query`); typed executor callees display the configured type
export. These are configuration additions to existing exports and introduce no
new Node functions or option types.
Namespace-local classes, interfaces, type aliases, enums, and type parameters
shadow imported types, including declarations later in the same lexical body.
A value-only local binding does not shadow a type import. Leaving that scope
restores the imported annotation; matching still requires the configured module
and export identity.
`resolveCheck` import rows include `computed: true` for non-literal
`import()` / `require()` specifiers, which are classified `unresolved`.
A `new URL("./file", import.meta.url)` row has `kind: "url"`. Its status is `unknown`
when the file is missing, unless `new URL()` itself is the first argument of a `Worker`
or `SharedWorker` constructor call and its path starts with `./` or `../` and has a
TypeScript or JavaScript extension: then a missing script is `unresolved`. A path without
`./` or `../` can also name a tsconfig alias or a workspace package.
`resolveCheck` also resolves recognized workspace package imports through the
same visible `exports`/`main` resolver as dependency `workspace` edges; missing or
blocked workspace subpaths are `unresolved`. Third-party and unmatched packages
remain `external`. The same classification applies to `resolveCheckDependencies`
without rediscovering files or parsing its prepared closure again. An alias with a
file keeps precedence. One without a file does not end the lookup: a builtin or an
installed package is then `external`. Declaration files satisfy only imports that
TypeScript removes from its output.
`importUsages` omits those computed rows and keeps string literals, including
expression-free templates such as ``require(`./mod`)``.
Reports with the same effective scope share
one request-scoped in-memory dataset. Sources, parsed metadata, and compact file
facts are reused; each normalized graph or symbol-index plan is built at most
once for its file universe. Distinct effective scopes are prepared independently.

When a request omits `tsconfig`, dependency traversal APIs (`dependencies` and
`dependents`/`related`) plus `tests plan` resolve TypeScript/JavaScript imports
with the nearest valid visible config whose `files`, `include`, and `exclude`
cover each importing file, walking upward through ancestor configs.
Project-referenced configs can also own files their project covers. Every valid
git-visible `tsconfig.json` participates. A `jsconfig.json` participates when no
visible `tsconfig.json` shares its directory, project references add their
configs. When no config covers a file, the nearest valid ancestor config is
used.

Without an explicit `tsconfig`, `importers()`, `exportsOf()`, `deadExports()` and
`callSites()` consider rooted configs, nested configs with an effective
`baseUrl`, and configs below those nested projects. Each importing file uses
its nearest covering config, so a child project can supply its own aliases
even when it has no `baseUrl` of its own.

An explicit `tsconfig` forces one config for the entire request.

[Node/N-API guide](../node-api.md)
