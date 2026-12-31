const { assert, test, readFileSync, join, packageRoot } = require("./context");
const { repositoryRoot, assertFixturesCompile } = require("./context");
require("./declarations-mock-rules");
const packageFile = (name) => readFileSync(join(packageRoot, name), "utf8");
test("related remains declared as a deprecated alias for dependents", () => {
  const declarations = packageFile("index.d.ts");
  assert.match(
    declarations,
    /\/\*\* @deprecated [^\n]*dependents\(\)[^\n]*\*\/\nexport function related\(/,
  );
  const esm = packageFile("index.mjs");
  assert.match(
    esm,
    /\/\*\* @deprecated [^\n]*dependents\(\)[^\n]*\*\/\nexport const related = cjs\.related;/,
  );
});

test("analyzeProject declarations mirror report-specific runtime requirements", () => {
  const traversalDeclarations = packageFile("traversal-types.d.ts");
  const analyzeProjectDeclarations = readFileSync(
    join(packageRoot, "analyze-project-types.d.ts"),
    "utf8",
  );
  assert.match(
    traversalDeclarations,
    /export type SymbolsOptions = SymbolsListOptions \| SymbolsSignatureImpactOptions;/,
  );
  assert.match(
    packageFile("index.d.ts"),
    /options: WithInvocationOptions<SymbolsOptions>,\n\): Promise<WithInvocationResult<SymbolsResult \| SignatureImpactResult>>;/,
  );
  assert.match(traversalDeclarations, /mode: "signature-impact";\n  symbol: string;/);
  assert.match(
    traversalDeclarations,
    /export interface CheckOptions extends ProjectScopeOptions \{[\s\S]*?effort\?: Effort;[\s\S]*?includeSuppressed\?: boolean;/,
  );
  const projectDeclarations = packageFile("project-option-types.d.ts");
  assert.doesNotMatch(projectDeclarations, /effort|includeSuppressed/);
  assert.match(
    packageFile("check-report-types.d.ts"),
    /export interface AnalysisFallback \{[\s\S]*?rule: string;[\s\S]*?partner: string;[\s\S]*?requested: Effort;[\s\S]*?effective: Effort;/,
  );
  assert.match(
    packageFile("index.d.ts"),
    /check\(\s*options\?: WithInvocationOptions<CheckOptions>,?\s*\): Promise<WithInvocationResult<CheckReport>>;/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "symbols"; id\?: string } & \(SymbolsListOptions \| SymbolsSignatureImpactOptions\)/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "importUsages"; id\?: string } & Omit<ImportUsagesOptions, "root">/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /export type BatchedTraverseOptions = TraverseOptions & Pick<ProjectScopeOptions, "config">/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "dependencies"; id\?: string } & BatchedDependencyTraverseOptions/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "resolveCheckDependencies";\n      id\?: string;\n      dependencyReportIds: string\[\];\n      \/\*\* Project root\. Defaults to the current working directory\. \*\/\n      root\?: string;\n      \/\*\* Path to tsconfig\.json for alias resolution\. Searched upward if omitted\. \*\/\n      tsconfig\?: string;\n      \/\*\* Path to the no-mistakes config file \(e\.g\. \.no-mistakes\.yml\)\. Auto-discovered in root if omitted\. \*\/\n      config\?: string;/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "dependents"; id\?: string } & BatchedTraverseOptions/,
  );
  assert.doesNotMatch(
    analyzeProjectDeclarations,
    /Omit<\s*TraverseOptions,\s*"root" \| "tsconfig"/,
  );
  assert.match(
    packageFile("index.d.ts"),
    /options\?: WithInvocationOptions<ImportUsagesOptions>,\n\): Promise<WithInvocationResult<ImportUsagesResult>>;/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /export type BatchedQueueRelatedOptions = BatchedRootTsConfigOptions<QueueRelatedOptions>/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /export type BatchedServerRouteRelatedOptions =\s+BatchedRootTsConfigOptions<ServerRouteRelatedOptions>/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "playwrightRelated"; id\?: string } & Omit<PlaywrightRelatedOptions,/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /export type BatchedReactUsagesOptions = ReactUsagesOptions;/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "reactAnalyze"; id\?: string \} & BatchedRootTsConfigOptions<ReactAnalyzeOptions>/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "reactCheck"; id\?: string \} & BatchedRootTsConfigOptions<ReactCheckOptions>/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "reactUsages"; id\?: string } & BatchedReactUsagesOptions/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /export type BatchedCheckOptions = Pick<[\s\S]*?"root" \| "tsconfig" \| "config" \| "includeSuppressed" \| "effort"[\s\S]*?>/,
  );
  assert.doesNotMatch(
    analyzeProjectDeclarations,
    /export type BatchedCheckOptions = Pick<[\s\S]*?"include" \| "includeSuppressed"/,
  );
  assert.match(analyzeProjectDeclarations, /type: "check"; id\?: string } & BatchedCheckOptions/);
  assert.match(
    analyzeProjectDeclarations,
    /type: "importers"; id\?: string } & BatchedQueryFileOptions<ImportersOptions>/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "fetches"; id\?: string } & BatchedRootConfigOptions<FetchesOptions>/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "testsPlan"; id\?: string } & BatchedRootTsConfigOptions<\s*BatchedJsonOptions<TestsPlanOptions>\s*>/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "lockfileDiff"; id\?: string } & Omit<LockfileDiffOptions, "root">/,
  );
  assert.match(
    analyzeProjectDeclarations,
    /type: "validateMermaidMarkdown"; id\?: string } & MermaidValidationOptions/,
  );
  assert.match(
    packageFile("check-report-types.d.ts"),
    /export type SuppressedFindingDomain[\s\S]*\| "incomplete";/,
  );
  assert.match(packageFile("check-report-types.d.ts"), /domain: SuppressedFindingDomain;/);
  assert.match(packageFile("check-report-types.d.ts"), /unprovenMemberQuerySql\?: number;/);
  assert.match(
    packageFile("check-report-types.d.ts"),
    /analysisFallbacks\?: AnalysisFallback\[\];/,
  );
  assert.match(packageFile("report-types.d.ts"), /export \* from "\.\/check-report-types";/);
  assert.match(packageFile("types.d.ts"), /export \* from "\.\/report-types";/);
  assert.match(packageFile("types.d.ts"), /export \* from "\.\/analyze-project-types";/);
  assert.match(packageFile("index.d.ts"), /export \* from "\.\/types";/);
});

test("analyzeProject narrows effects and RSC callers to their standalone report types", () => {
  const fixtures = join(repositoryRoot, "fixtures/node-api/batched-reports");
  assertFixturesCompile([join(fixtures, "clean.mts"), join(fixtures, "narrow.mts")], (ts) => ({
    noEmit: true,
    strict: true,
    skipLibCheck: true,
    types: [],
    target: ts.ScriptTarget.ESNext,
    module: ts.ModuleKind.NodeNext,
  }));
});

test("query annotation configuration exposes the unknown SQL policy", () => {
  const types = packageFile("postgres-query-annotation-types.d.ts");
  assert.match(types, /export type PostgresUnanalyzableSql = Exclude<Unanalyzable, "error">;/);
  assert.match(types, /import type \{ Effort, Unanalyzable \} from "\.\/traversal-types";/);
  assert.match(types, /export interface PostgresRequireQueryAnnotationOptions/);
  assert.match(types, /effort\?: Effort;/);
  assert.match(
    types,
    /@deprecated At effort "low" only; ignored there and warns when configured\. Still used at effort "max"\./,
  );
  assert.match(types, /unanalyzable\?: Unanalyzable;/);
  assert.match(types, /unanalyzableSql\?: PostgresUnanalyzableSql/);
  const traversal = packageFile("traversal-types.d.ts");
  assert.match(traversal, /export type Effort = "low" \| "max";/);
  assert.match(traversal, /Unanalyzable = "report" \| "advise" \| "ignore" \| "error";/);
  assert.match(packageFile("types.d.ts"), /export \* from "\.\/postgres-query-annotation-types";/);
});

test("test-no-retries exposes the cap used for Bun defaults", () => {
  const declaration = packageFile("test-reliability-types.d.ts");
  assert.match(declaration, /export interface TestNoRetriesOptions \{[^}]*maxRetries\?: number;/);
});

test("dead export reasons are named and optional", () => {
  const source = packageFile("query-types.d.ts");
  assert.match(source, /export type DeadExportReason =/);
  for (const reason of [
    "next-page",
    "next-config",
    "next-route",
    "react-router-route",
    "react-router-root",
    "react-router-server-entry",
    "react-router-unknown",
    "vite-config",
    "vitest-config",
    "angular-file-replacement",
    "angular-server",
    "go-interface",
    "go-test",
    "csharp-extension",
  ]) {
    assert.match(source, new RegExp(`\\| "${reason}"`));
  }
  assert.match(source, /reason\?: DeadExportReason;/);
});
