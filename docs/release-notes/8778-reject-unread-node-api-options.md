---
section: breaking
---

### Node API functions reject options that they do not read

Several functions of the Node API accepted an option and then ignored it. Each
one now uses the option or, apart from the project options named below, rejects
its promise with the option's name, for example
``unknown field `depth` for `serverRouteList` ``. The same applies to the
options of a report in `analyzeProject()`. The
[option table](../../plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md#options-each-function-reads)
lists what each function reads.

These options now have an effect, so a call that already passes them can return
a different result:

- `config` on `queues`, `queueEdges`, `queueRelated`, `serverRoutes`,
  `serverRouteList`, `serverRouteEdges`, `serverRouteRelated` and
  `serverContracts`. A file that does not exist rejects the call. Before, these
  functions always read the configuration that they discovered in `root`.
- `files` on `reactAnalyze`, `reactCheck` and `reactUsages`: the same input as
  `targets`.
- `roots` on `queueEdges`, `queueRelated` and `serverRouteList`: the same input
  as `files`.
- `files` next to `roots` on `serverRouteEdges`, `serverRouteRelated` and
  `serverContracts`: both lists are read. Before, `files` was ignored.

These options are still accepted without an effect, so that one project object
with `root`, `tsconfig` and `config` fits most TypeScript-aware functions that
took it before: `tsconfig` on `resolveConfig`, and `config` on `symbols` in
list mode. Exceptions: the Playwright functions (`playwrightCheck`,
`playwrightEdges`, `playwrightRelated`, `playwrightTests`), the `infra*`
functions (`infraResourceRefs`, `infraOutputs`, `infraTestFor`) and
`postgresLockInventory` reject `tsconfig`, and `writePlanningImpactArtifacts`
rejects `tsconfig` and `config` — pass only the fields listed for each function
in the option table. The React functions now read `tsconfig`; see
[Node React calls](../release-notes.md#node-react-calls-use-tsconfig-and-reject-a-missing-or-invalid-file).

These options are rejected. Remove them; the result stays the same:

- `effort` everywhere except in `check`, `writeCheckBaseline` and `check` reports.
- `files`, `roots`, `targets`, `filters`, `depth`, `direction`, `target`, `include`
  and `assertNoFetch` on a function that has no use for them, such as `files` on
  `queueCheck` or `check`, and `depth` on `reactAnalyze`.
- `includeDiagnostics` on functions that do not read it (such as `queueEdges`
  or `reactUsages`), and `check` flags (`only`, `skip`, `base`,
  `includeSuppressed`, etc.) on functions that are not checks.
- `timings` and `allowGrowth` on a `check` report in `analyzeProject()`.
- `files` on `playwrightCheck` and `playwrightEdges`; `assertUniqueTestIds` and
  `assertUniqueHtmlIds` on every Playwright function except `playwrightCheck`.
- `symbol` on `symbols` in list mode; `kinds` and `include` in signature-impact
  mode.
- The inputs of another infra function, such as `address` on `infraOutputs`.
- `plan` next to `planJson`. `planJson` was used, so remove `plan`.
- Unknown keys in `postgresLockInventory` (including `tsconfig`),
  `writePlanningImpactArtifacts` (including `tsconfig` and `config`), and the
  sources and resolved imports of `parsePostgresSql` and
  `extractExecutedPostgresSql`.

The `.d.ts` types changed in the same way. `ProjectOptions` keeps `root`,
`tsconfig`, `config` and `filters`; use the type of the function for the others,
such as `QueueEdgesOptions` or `ReactAnalyzeOptions`. `PlaywrightOptions` and
`InfraOptions` keep only what all functions of the group read. `SymbolsOptions`,
`QueueRelatedOptions`, `TestsWhyOptions` and `TestsPlanDocumentOptions` are now
union types, so an interface cannot extend them any more; use a type alias with
`&`. A wrapper that passes `mode: SymbolsMode` as a variable to `symbols` must
choose the mode first, because each mode has its own options.

`no-mistakes queues edges`, `queues related` and every `server` subcommand accept
`--config <path>`. No CLI option is newly rejected.
