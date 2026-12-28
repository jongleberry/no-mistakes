const { assert, test, readFileSync, join, packageRoot } = require("./context");
const { repositoryRoot, assertFixturesCompile } = require("./context");

test("related remains declared as a deprecated alias for dependents", () => {
  const declarations = readFileSync(join(packageRoot, "index.d.ts"), "utf8");
  assert.match(
    declarations,
    /\/\*\* @deprecated [^\n]*dependents\(\)[^\n]*\*\/\nexport function related\(/,
  );
  const esm = readFileSync(join(packageRoot, "index.mjs"), "utf8");
  assert.match(
    esm,
    /\/\*\* @deprecated [^\n]*dependents\(\)[^\n]*\*\/\nexport const related = cjs\.related;/,
  );
});

test("analyzeProject declarations mirror report-specific runtime requirements", () => {
  const traversalDeclarations = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");
  const analyzeProjectDeclarations = readFileSync(
    join(packageRoot, "analyze-project-types.d.ts"),
    "utf8",
  );
  assert.match(
    traversalDeclarations,
    /export type SymbolsOptions = SymbolsListOptions \| SymbolsSignatureImpactOptions;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index.d.ts"), "utf8"),
    /options: WithInvocationOptions<SymbolsOptions>,\n\): Promise<WithInvocationResult<SymbolsResult \| SignatureImpactResult>>;/,
  );
  assert.match(traversalDeclarations, /mode: "signature-impact";\n  symbol: string;/);
  assert.match(
    traversalDeclarations,
    /export interface CheckOptions extends ProjectScopeOptions \{[\s\S]*?effort\?: Effort;[\s\S]*?includeSuppressed\?: boolean;/,
  );
  const projectDeclarations = readFileSync(join(packageRoot, "project-option-types.d.ts"), "utf8");
  assert.doesNotMatch(projectDeclarations, /effort|includeSuppressed/);
  assert.match(
    readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8"),
    /export interface AnalysisFallback \{[\s\S]*?rule: string;[\s\S]*?partner: string;[\s\S]*?requested: Effort;[\s\S]*?effective: Effort;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index.d.ts"), "utf8"),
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
    readFileSync(join(packageRoot, "index.d.ts"), "utf8"),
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
    /type: "testsPlan"; id\?: string } & BatchedRootTsConfigOptions<TestsPlanOptions>/,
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
    readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8"),
    /export type SuppressedFindingDomain[\s\S]*\| "incomplete";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8"),
    /domain: SuppressedFindingDomain;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8"),
    /unprovenMemberQuerySql\?: number;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8"),
    /analysisFallbacks\?: AnalysisFallback\[\];/,
  );
  assert.match(
    readFileSync(join(packageRoot, "report-types.d.ts"), "utf8"),
    /export \* from "\.\/check-report-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/report-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/analyze-project-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index.d.ts"), "utf8"),
    /export \* from "\.\/types";/,
  );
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
  const types = readFileSync(join(packageRoot, "postgres-query-annotation-types.d.ts"), "utf8");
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
  const traversal = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");
  assert.match(traversal, /export type Effort = "low" \| "max";/);
  assert.match(traversal, /Unanalyzable = "report" \| "advise" \| "ignore" \| "error";/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/postgres-query-annotation-types";/,
  );
});

test("test-no-retries exposes the cap used for Bun defaults", () => {
  const declaration = readFileSync(join(packageRoot, "test-reliability-types.d.ts"), "utf8");
  assert.match(declaration, /export interface TestNoRetriesOptions \{[^}]*maxRetries\?: number;/);
});

test("Rust symbol owners have exported candidate and reference types", () => {
  const impact = readFileSync(join(packageRoot, "signature-impact-types.d.ts"), "utf8");
  const queries = readFileSync(join(packageRoot, "query-types.d.ts"), "utf8");
  for (const types of [impact, queries]) {
    assert.ok(types.includes("ambiguous?: boolean;"));
    assert.match(types, /candidates\?: .*RustSymbolCandidate\[\];/);
  }
  assert.ok(impact.includes("references: RustSymbolReference[];"));
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \{ RustSymbolCandidate, RustSymbolReference \}/,
  );
});
