require("./api-tests/python-runner-native");
require("./api-tests/rule-examples");
require("./api-tests/declarations-indexed-predicates");
require("./api-tests/declarations-enqueue-patterns");
require("./api-tests/declarations-download-integrity");
require("./api-tests/declarations-pnpm-release-age");
require("./api-tests/declarations-diagnostics");
require("./api-tests/diagnostics");
require("./api-tests/proxy");
require("./api-tests/planning");
require("./api-tests/exports");
require("./api-tests/invocation-errors");
require("./api-tests/declarations-core");
require("./api-tests/declarations-rust");
require("./api-tests/option-effects");
require("./api-tests/declarations-finite-set");
require("./api-tests/declarations-lockfile");
require("./api-tests/declarations-sql-relations");
require("./api-tests/declarations-string-literals");
require("./api-tests/declarations-static-call-properties");
require("./api-tests/declarations-unbounded");
require("./api-tests/declarations-uncertain-selectors");
require("./api-tests/declarations-export-invariants");
require("./api-tests/declarations-mutable");
require("./api-tests/declarations-test-state-mutation");
require("./api-tests/declarations-live-repository-scan");
require("./api-tests/declarations-test-no-skips");
require("./api-tests/declarations-postgres");
require("./api-tests/declarations-postgres-executors");
require("./api-tests/declarations-postgres-catalog-facts");
require("./api-tests/postgres-idempotent-insert");
require("./api-tests/postgres-lock-inventory");
require("./api-tests/declarations-grouping");
require("./api-tests/declarations-duplicate-keyed-lookups");
require("./api-tests/declarations-graph");
require("./api-tests/declarations-import-roles");
require("./api-tests/declarations-queue-factories");
require("./api-tests/queue-single-flight");
require("./api-tests/rust-workspace-aliases");
require("./api-tests/declarations-executor-diagnostics");
require("./api-tests/declarations-analysis");
require("./api-tests/declarations-react");
require("./api-tests/route-diagnostics");
require("./api-tests/declarations-export-kind");
require("./api-tests/declarations-sql");
require("./api-tests/declarations-audit");
require("./api-tests/declarations-runtime");
require("./api-tests/declarations-server-routes");
require("./api-tests/declarations-compact-json");
require("./api-tests/declarations-saved-artifacts");

const {
  assert,
  test,
  readFileSync,
  join,
  packageRoot,
  assertFixturesCompile,
} = require("./api-tests/context");

test("server contracts expose route diagnostics", () => {
  const types = readFileSync(join(packageRoot, "server-contract-types.d.ts"), "utf8");
  assert.match(
    types,
    /export interface ServerContractsReport \{[^}]*diagnostics: ServerRouteDiagnostic\[\];/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index-server.d.ts"), "utf8"),
    /export interface ServerRouteDiagnostic \{\s*severity: "warning";\s*file: string;\s*line: number;\s*message: string;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/server-contract-types";/,
  );
});

test("declared filesystem settings expose source selection", () => {
  const types = readFileSync(join(packageRoot, "resolve-config-types.d.ts"), "utf8");
  assert.match(types, /skipFiles\?: string\[\];/);
  assert.match(types, /maxFileSize\?: number;/);
  assert.match(types, /skipMinified\?: boolean;/);
});

test("cache setup policy exports both workflow selectors", () => {
  const options = readFileSync(
    join(packageRoot, "github-actions-cache-setup-policy-types.d.ts"),
    "utf8",
  );
  assert.match(options, /export interface GitHubActionsCacheSetupPolicyOptions/);
  assert.match(options, /export interface GitHubActionsCacheKeyShape/);
  assert.match(options, /export interface GitHubActionsSetupDeadline/);
  assert.match(options, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/github-actions-cache-setup-policy-types";/,
  );
});

test("github-actions-pinned-hash images option is publicly named", () => {
  const declaration = readFileSync(
    join(packageRoot, "github-actions-pinned-hash-types.d.ts"),
    "utf8",
  );
  assert.match(declaration, /export interface GithubActionsPinnedHashOptions \{/);
  assert.match(declaration, /images\?: boolean;/);
  assert.match(declaration, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/github-actions-pinned-hash-types";/,
  );
});

test("module mock lint options name the keys each rule reads", () => {
  const declarations = readFileSync(
    join(packageRoot, "..", "eslint-plugin-no-mistakes", "src", "index.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface ModuleMockIntegrationExports \{/);
  const boundary = declarations.match(/export interface ModuleMockBoundaryOptions \{([^}]+)\}/);
  assert.ok(boundary, "ModuleMockBoundaryOptions must be exported");
  assert.match(boundary[1], /baseline\?: \[string, string, number\]\[\];/);
  assert.match(boundary[1], /requireLiteralSpecifiers\?: boolean;/);
  assert.match(boundary[1], /integrationExports\?: ModuleMockIntegrationExports;/);
  assert.match(boundary[1], /unanalyzable\?: RuleUnanalyzable;/);
  assert.match(declarations, /export type ModuleMockPreservingHelper =/);
  const portable = readFileSync(
    join(packageRoot, "..", "eslint-plugin-no-mistakes", "src", "portable-options.d.ts"),
    "utf8",
  );
  assert.match(
    portable,
    /export interface ModuleMockPreservingHelper \{\s*source: string;\s*imported: string;\s*\}/,
  );
  const preserve = declarations.match(
    /export interface ModuleMockPreserveExportsOptions \{([^}]+)\}/,
  );
  assert.ok(preserve, "ModuleMockPreserveExportsOptions must be exported");
  assert.match(preserve[1], /baseline\?: \[string, string\]\[\];/);
  assert.match(preserve[1], /internalSpecifiers\?: string\[\];/);
  assert.match(preserve[1], /preservingHelpers\?: ModuleMockPreservingHelper\[\];/);
  assert.match(preserve[1], /unanalyzable\?: RuleUnanalyzable;/);
});

test("openai chat completions lint options are publicly declared", () => {
  const pluginRoot = join(packageRoot, "..", "eslint-plugin-no-mistakes", "src");
  const declarations = readFileSync(join(pluginRoot, "index.d.ts"), "utf8");
  assert.match(declarations, /export type OpenAiNoChatCompletionsOptions = OpenAiChatOptions;/);
  const options = readFileSync(join(pluginRoot, "openai-no-chat-completions-options.d.ts"), "utf8");
  assert.match(options, /export interface OpenAiNoChatCompletionsOptions \{/);
  assert.match(options, /modules: string\[\];/);
  assert.match(options, /chain\?: string\[\];/);
  assert.match(options, /message\?: string;/);
});

test("typed enqueue fake lint options are publicly declared", () => {
  const declarations = readFileSync(
    join(packageRoot, "..", "eslint-plugin-no-mistakes", "src", "index.d.ts"),
    "utf8",
  );
  const options = declarations.match(/export interface TestNoTypedEnqueueFakeOptions \{([^}]+)\}/);
  assert.ok(options, "TestNoTypedEnqueueFakeOptions must be exported");
  assert.match(options[1], /singleExportPattern\?: string;/);
  assert.match(options[1], /moduleGlobs\?: string\[\];/);
});

test("postgres eslint options name the unanalyzable policy", () => {
  const pluginSrc = join(packageRoot, "..", "eslint-plugin-no-mistakes", "src");
  const declarations = readFileSync(join(pluginSrc, "postgres-options.d.ts"), "utf8");
  assert.match(
    declarations,
    /export type PostgresUnanalyzable = "advise" \| "report" \| "ignore";/,
  );
  const adapterOptions = declarations.match(
    /export interface PostgresNoExecutorAdapterOptions \{([\s\S]*?)\n\}/,
  );
  assert.ok(adapterOptions, "PostgresNoExecutorAdapterOptions must be exported");
  assert.match(adapterOptions[1], /unanalyzable\?: PostgresUnanalyzable;/);
  assert.match(
    declarations,
    /export interface PostgresPoolRequiresErrorListenerOptions \{[\s\S]*?unanalyzable\?: PostgresUnanalyzable;/,
  );
  assert.match(
    declarations,
    /export interface PostgresTransactionFactory \{[\s\S]*?module: string;[\s\S]*?export: string;[\s\S]*?endMethods\?: string\[\];[\s\S]*?poolArgument\?: number;/,
  );
  assert.match(
    declarations,
    /export interface PostgresTransactionEndHelper \{[\s\S]*?module: string;[\s\S]*?export: string;[\s\S]*?transactionArgument\?: number;/,
  );
  assert.match(
    declarations,
    /export interface PostgresNoExternalCallWhileHoldingClientOptions \{[\s\S]*?allowModules\?: string\[\];[\s\S]*?allowReceivers\?: string\[\];[\s\S]*?checkoutHelpers\?: string\[\];[\s\S]*?extraModules\?: string\[\];[\s\S]*?externalModules\?: string\[\];[\s\S]*?poolFactories\?: string\[\];[\s\S]*?transactionEndHelpers\?: PostgresTransactionEndHelper\[\];[\s\S]*?transactionFactories\?: PostgresTransactionFactory\[\];[\s\S]*?transactionHelpers\?: string\[\];/,
  );
  assert.match(
    declarations,
    /export interface PostgresNoPoolQueryWhileHoldingClientOptions \{[\s\S]*?checkoutHelpers\?: string\[\];[\s\S]*?extraModules\?: string\[\];[\s\S]*?poolFactories\?: string\[\];[\s\S]*?transactionHelpers\?: string\[\];/,
  );
  const index = readFileSync(join(pluginSrc, "index.d.ts"), "utf8");
  for (const name of [
    "PostgresNoExecutorAdapterMode",
    "PostgresUnanalyzable",
    "PostgresExecutorOptions",
    "PostgresNoManualTransactionOptions",
    "NoUnboundedDrainLoopOptions",
    "PostgresNonWritingCallee",
    "PostgresNoExecutorAdapterOptions",
    "PostgresNoUnboundedQueryFanoutOptions",
    "PostgresPoolRequiresErrorListenerOptions",
    "PostgresTransactionFactory",
    "PostgresTransactionEndHelper",
    "PostgresNoExternalCallWhileHoldingClientOptions",
    "PostgresNoPoolQueryWhileHoldingClientOptions",
  ]) {
    assert.match(index, new RegExp(`export type ${name} =\\s+PgOptions\\.${name};`));
  }
});

test("forbidden dependency selectors and origin exceptions have public option types", () => {
  const declarations = readFileSync(join(packageRoot, "forbidden-dependency-types.d.ts"), "utf8");
  assert.match(declarations, /export interface ForbiddenDependencyException \{/);
  assert.match(declarations, /export interface ForbiddenDependenciesOptions \{/);
  assert.match(declarations, /roots: string\[\];/);
  assert.match(declarations, /excludeRoots\?: string\[\];/);
  assert.match(declarations, /forbiddenModules\?: string\[\];/);
  assert.match(declarations, /forbiddenFiles\?: string\[\];/);
  assert.match(declarations, /relationships\?: Relationship\[\];/);
  assert.match(declarations, /includeTypeImports\?: boolean;/);
  assert.match(declarations, /exceptions\?: ForbiddenDependencyException\[\];/);
  assert.match(declarations, /allowedFiles: string\[\];/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/forbidden-dependency-types";/,
  );

  const pluginSrc = join(packageRoot, "..", "eslint-plugin-no-mistakes", "src");
  const localPolicy = readFileSync(join(pluginSrc, "local-policy-options.d.ts"), "utf8");
  assert.match(localPolicy, /export type RestrictedApiTarget = RestrictedApiTargetFields &/);
  assert.match(localPolicy, /sourcePattern: string;/);
  assert.match(localPolicy, /includeTypeMembers\?: boolean;/);
  assert.match(localPolicy, /reportComputedSpecifiers\?: boolean;/);
  assert.match(localPolicy, /getterPathPatterns\?: string\[\];/);
  assert.match(
    localPolicy,
    /export interface RestrictedApiUsageOptions \{[\s\S]*?includeTypeImports\?: boolean;[\s\S]*?targets\?: RestrictedApiTarget\[\];/,
  );
  assert.match(localPolicy, /allImportDeclarations\?: boolean;/);
  assert.match(localPolicy, /allowDynamicImports\?: boolean;/);
  assert.match(localPolicy, /includeSubpaths\?: boolean;/);
  assert.match(localPolicy, /identifierNamePatterns\?: string\[\];/);
  const pluginIndex = readFileSync(join(pluginSrc, "index.d.ts"), "utf8");
  assert.match(pluginIndex, /export type RestrictedApiTarget = Policy\.RestrictedApiTarget;/);
  assert.match(
    pluginIndex,
    /export type RestrictedApiUsageOptions = Policy\.RestrictedApiUsageOptions;/,
  );
});

test("action timeout pair exports the optional nested deadline comparison", () => {
  const declarations = readFileSync(
    join(packageRoot, "github-actions-action-timeout-pair-types.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface GithubActionsActionTimeoutPairOptions \{/);
  assert.match(declarations, /nestedBelowStepTimeout\?: boolean;/);
  assert.match(declarations, /unanalyzable\?: Unanalyzable;/);
});

test("annotation literal helpers remain an exported option and verdict profile", () => {
  for (const file of ["postgres-query-annotation-types.d.ts", "check-report-types.d.ts"]) {
    assert.match(readFileSync(join(packageRoot, file), "utf8"), /sqlLiteralHelpers\?: string\[\];/);
  }
});

test("check reports expose named prerequisite failure contracts", () => {
  const declarations = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface CheckFailure \{[\s\S]*?consumer: string;[\s\S]*?file\?: string;[\s\S]*?property\?: string;[\s\S]*?message: string;/,
  );
  assert.match(declarations, /incomplete\?: CheckFailure\[\];/);
  assert.match(
    readFileSync(join(packageRoot, "report-types.d.ts"), "utf8"),
    /export \* from "\.\/check-report-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/report-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index.d.ts"), "utf8"),
    /export \* from "\.\/types";/,
  );
});

test("Playwright coverage exposes named optional matcher warnings", () => {
  const declarations = readFileSync(join(packageRoot, "report-types.d.ts"), "utf8");
  assert.match(declarations, /export interface PlaywrightCoverageReport/);
  assert.match(declarations, /  warnings\?: string\[\]/);
  assert.match(
    readFileSync(join(packageRoot, "playwright-report-types.d.ts"), "utf8"),
    /  nextConfigWarnings\?: string\[\]/,
  );
  assert.match(declarations, /  browserSettingWarnings\?: string\[\]/);
  const index = readFileSync(join(packageRoot, "index.d.ts"), "utf8");
  assert.match(index, /playwrightCheck\([\s\S]*?Promise<PlaywrightCoverageReport>/);
});

test("coverage assertion owner options are public and bounded", () => {
  const declaration = readFileSync(
    join(packageRoot, "coverage-assertion-owner-types.d.ts"),
    "utf8",
  );
  for (const name of [
    "CoverageProducerFunction",
    "CoverageAssertionImport",
    "CoverageAssertionOwnership",
    "CoverageProducerAssertionOwnerOptions",
  ]) {
    assert.match(declaration, new RegExp("export interface " + name));
  }
  for (const field of [
    "producers:",
    "assertions:",
    "ownership?:",
    "maxDepth?:",
    "maxNodes?:",
    "unanalyzable?:",
  ])
    assert.ok(declaration.includes(field));
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      "./coverage-assertion-owner-types",
    ),
  );
});

test("forbidden lint suppression options expose exact directive choices", () => {
  const declaration = readFileSync(join(packageRoot, "lint-suppression-types.d.ts"), "utf8");
  assert.match(declaration, /export type ForbiddenLintSuppressionDirective\s*=/);
  assert.match(declaration, /export interface ForbiddenLintSuppressionsOptions/);
  for (const directive of [
    "eslint-disable",
    "eslint-disable-line",
    "eslint-disable-next-line",
    "oxlint-disable",
    "oxlint-disable-line",
    "oxlint-disable-next-line",
    "@ts-ignore",
    "@ts-expect-error",
    "@ts-nocheck",
    "biome-ignore",
    "#pragma warning disable",
    "SuppressMessage",
    "swiftlint:disable",
    "swiftlint:disable:this",
    "swiftlint:disable:next",
    "swiftlint:disable:previous",
    "noqa",
    "ruff: noqa",
    "type: ignore",
    "nolint",
    "lint:ignore",
  ]) {
    assert.ok(declaration.includes(`"${directive}"`));
  }
  for (const field of [
    "files: string[];",
    "ruleIds?: string[];",
    "rulePrefixes?: string[];",
    "directives?: ForbiddenLintSuppressionDirective[];",
    "banBlanketDisable?: boolean;",
    "message?: string;",
  ]) {
    assert.ok(declaration.includes(field));
  }
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes("./lint-suppression-types"),
  );
});

test("lint rule enforcement exposes the shared check options", () => {
  const declaration = readFileSync(join(packageRoot, "lint-suppression-types.d.ts"), "utf8");
  const reportTypes = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  assert.match(reportTypes, /export interface FindingCause[\s\S]*"lint-prerequisite"/);
  assert.match(reportTypes, /uncoveredLines\?: number\[\];/);
  assert.match(
    declaration,
    /export type LintRuleEnforcementLinter = "eslint" \| "oxlint" \| "eslint-legacy" \| "biome";/,
  );
  assert.match(
    declaration,
    /export interface LintRuleEnforcementOptions[\s\S]*linter: LintRuleEnforcementLinter;[\s\S]*configFile: string;[\s\S]*requiredRules: string\[\];/,
  );
});

test("Dependabot cooldown policy has exported option types", () => {
  const declaration = readFileSync(
    join(packageRoot, "dependabot-cooldown-policy-types.d.ts"),
    "utf8",
  );
  assert.match(declaration, /export interface DependabotCooldownPolicyOptions/);
  assert.match(declaration, /minimumDays: number;/);
  assert.match(declaration, /requireOpenPullRequestsLimit\?: boolean;/);
  assert.match(declaration, /allowedCooldownExcludes\?: string\[\];/);
  assert.match(declaration, /exemptEcosystems\?: string\[\];/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/dependabot-cooldown-policy-types";/,
  );
});

test("shell compatibility rules expose optional path globs", () => {
  const declaration = readFileSync(join(packageRoot, "shell-compatibility-types.d.ts"), "utf8");
  assert.match(declaration, /import type \{ Unanalyzable \} from "\.\/traversal-types";/);
  for (const name of ["BashEmptyArrayNounsetOptions", "ZshReadonlyParameterOptions"]) {
    assert.match(
      declaration,
      new RegExp(`export interface ${name} \\{[^}]*files\\?: string\\[\\];`),
    );
  }
  assert.match(
    declaration,
    /export interface BashEmptyArrayNounsetOptions \{[^}]*unanalyzable\?: Unanalyzable;/s,
  );
});

test("check rule options compile from the package root", () => {
  const repositoryRoot = join(packageRoot, "..", "..");
  assertFixturesCompile(
    [
      join(repositoryRoot, "fixtures/node-api/check-selectors/public.mts"),
      join(repositoryRoot, "fixtures/node-api/check-contracts/public.ts"),
      join(repositoryRoot, "fixtures/node-api/complexity/public.mts"),
      join(repositoryRoot, "fixtures/node-api/dependabot-cooldown-policy/public.mts"),
      join(repositoryRoot, "fixtures/node-api/dynamodb-access-safety/public.mts"),
      join(repositoryRoot, "fixtures/node-api/finite-set-consistency/public.mts"),
      join(repositoryRoot, "fixtures/node-api/forbidden-lint-suppressions/public.mts"),
      join(repositoryRoot, "fixtures/node-api/github-actions-docker-host-ports/public.mts"),
      join(repositoryRoot, "fixtures/node-api/github-actions-env-policy/public.mts"),
      join(repositoryRoot, "fixtures/node-api/github-actions-no-poll-wait-job/public.mts"),
      join(repositoryRoot, "fixtures/node-api/github-actions-run-command-policy/public.mts"),
      join(repositoryRoot, "fixtures/node-api/gh-api-argument-safety/public.mts"),
      join(repositoryRoot, "fixtures/node-api/github-actions-step-timeouts/public.mts"),
      join(repositoryRoot, "fixtures/node-api/github-actions-workflow-script-paths/public.mts"),
      join(repositoryRoot, "fixtures/node-api/no-fresh-idempotency-key-in-retry/public.mts"),
      join(repositoryRoot, "fixtures/node-api/postgres-idempotent-insert/public.mts"),
      join(repositoryRoot, "fixtures/node-api/postgres-lock-inventory/public.mts"),
      join(repositoryRoot, "fixtures/node-api/postgres-sql-statement-policy/public.mts"),
      join(repositoryRoot, "fixtures/node-api/pnpm-release-age-policy/public.mts"),
      join(repositoryRoot, "fixtures/node-api/postgres-rule-inputs/public.mts"),
      join(repositoryRoot, "fixtures/node-api/queue-rate-limit-error-delay/public.mts"),
      join(repositoryRoot, "fixtures/node-api/rule-analysis-inputs/public.mts"),
      join(repositoryRoot, "fixtures/node-api/shell-compatibility/public.mts"),
      join(repositoryRoot, "fixtures/node-api/test-fixture-size-cap/public.mts"),
      join(repositoryRoot, "fixtures/node-api/test-reliability/public.mts"),
      join(repositoryRoot, "fixtures/node-api/vitest-default-excludes/public.mts"),
      join(repositoryRoot, "fixtures/node-api/vitest-project-policy/public.mts"),
    ],
    (ts) => ({
      noEmit: true,
      strict: true,
      skipLibCheck: true,
      types: [],
      target: ts.ScriptTarget.ESNext,
      module: ts.ModuleKind.NodeNext,
      moduleResolution: ts.ModuleResolutionKind.NodeNext,
      baseUrl: repositoryRoot,
      paths: { "no-mistakes": ["packages/no-mistakes/index.d.ts"] },
      ignoreDeprecations: "6.0",
    }),
  );
});

test("test-no-retries exposes optional config factory path globs and fixture exports", () => {
  const declaration = readFileSync(join(packageRoot, "test-reliability-types.d.ts"), "utf8");
  assert.match(
    declaration,
    /export interface PlaywrightFixtureExport \{[^}]*module: string;[^}]*export: string;/s,
  );
  assert.match(declaration, /export interface TestNoRetriesOptions \{[^}]*files\?: string\[\];/);
  assert.match(
    declaration,
    /export interface TestNoRetriesOptions \{[^}]*fixtures\?: PlaywrightFixtureExport\[\];/,
  );
  assert.match(declaration, /import type \{ Unanalyzable \} from ".\/traversal-types";/);
  assert.match(
    declaration,
    /export interface TestNoRetriesOptions \{[^}]*unanalyzable\?: Unanalyzable;/,
  );
  assert.match(
    declaration,
    /export interface PlaywrightNoSerialOptions \{[^}]*fixtures\?: PlaywrightFixtureExport\[\];/,
  );
});

test("production export test-only options require explicit production and test scope", () => {
  const declaration = readFileSync(
    join(packageRoot, "production-exports-test-only-types.d.ts"),
    "utf8",
  );
  assert.match(declaration, /export interface ProductionExportsOnlyUsedByTestsOptions/);
  assert.match(declaration, /productionRoots: string\[\];/);
  assert.match(declaration, /testGlobs\?: string\[\];/);
  assert.match(declaration, /testHelperRoots\?: string\[\];/);
  assert.match(declaration, /ignoreExportsUsedInFile\?: boolean;/);
  assert.match(declaration, /export interface PlatformConsumedExports/);
  assert.match(declaration, /generatedModules\?: string\[\];/);
  assert.match(declaration, /platformConsumedExports\?: PlatformConsumedExports\[\];/);
  assert.match(declaration, /unanalyzable\?: Unanalyzable;/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      "./production-exports-test-only-types",
    ),
  );
});

test("bounded statement options export key fan-out contracts", () => {
  const types = readFileSync(join(packageRoot, "postgres-bounded-statements-types.d.ts"), "utf8");
  assert.match(types, /export interface PostgresBoundedStatementsOptions/);
  assert.match(types, /export interface PostgresColumnBound \{\s*reason: string;/);
  assert.match(types, /export type PostgresViewBoundMode = "bounded" \| "unbounded";/);
  assert.match(types, /bounded fan-out\. \*\/\s*export interface PostgresColumnBound \{/);
  assert.match(types, /export interface PostgresColumnBoundEvidence \{/);
  assert.match(types, /proof\?: PostgresColumnBoundEvidence;/);
  assert.match(types, /reportUnverifiedColumnBounds\?: boolean;/);
  assert.match(types, /columnBounds\?: Record<string, PostgresColumnBound>;/);
  assert.match(types, /completeSetWrites\?: Record<string, string>;/);
  assert.match(
    types,
    /export type PostgresMaterializedBodyPolicy = "ignore" \| "advise" \| "report" \| "require-bound";/,
  );
  assert.match(types, /materializedBodies\?: PostgresMaterializedBodyPolicy;/);
  assert.match(types, /viewBounds\?: Record<string, PostgresViewBoundMode>;/);
  assert.match(types, /maxDomainRows\?: number;/);
  assert.match(types, /schemaCatalogPath\?: string;/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./postgres-bounded-statements-types";',
    ),
  );
});

test("identifier assertion contracts are shared by supported PostgreSQL rules", () => {
  const types = readFileSync(
    join(packageRoot, "postgres-sql-identifier-assertion-types.d.ts"),
    "utf8",
  );
  assert.match(types, /export interface PostgresSqlIdentifierAssertion/);
  assert.match(types, /module: string;/);
  assert.match(types, /name: string;/);
  assert.match(types, /allowlistArgument: number;/);
  for (const file of [
    "postgres-test-state-mutation-types.d.ts",
    "postgres-bounded-statements-types.d.ts",
  ]) {
    const options = readFileSync(join(packageRoot, file), "utf8");
    assert.match(options, /import type \{ PostgresSqlIdentifierAssertion \} from/);
    assert.match(options, /sqlIdentifierAssertions\?: PostgresSqlIdentifierAssertion\[\];/);
  }
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./postgres-sql-identifier-assertion-types";',
    ),
  );
});

test("raw SQL tag contracts are shared by supported PostgreSQL rules", () => {
  const types = readFileSync(join(packageRoot, "postgres-raw-sql-tag-types.d.ts"), "utf8");
  assert.match(types, /export interface PostgresRawSqlTag/);
  assert.match(types, /module: string;/);
  assert.match(types, /name: string;/);
  for (const file of [
    "postgres-test-state-mutation-types.d.ts",
    "postgres-bounded-statements-types.d.ts",
  ]) {
    const options = readFileSync(join(packageRoot, file), "utf8");
    assert.match(options, /import type \{ PostgresRawSqlTag \} from/);
    assert.match(options, /rawSqlTags\?: PostgresRawSqlTag\[\];/);
  }
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./postgres-raw-sql-tag-types";',
    ),
  );
});

test("SQL executor profiles expose rule-local identifier and raw tag contracts", () => {
  const report = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  assert.match(report, /import type \{ PostgresSqlIdentifierAssertion \} from/);
  assert.match(report, /import type \{ PostgresRawSqlTag \} from/);
  assert.match(report, /sqlIdentifierAssertions\?: PostgresSqlIdentifierAssertion\[\];/);
  assert.match(report, /rawSqlTags\?: PostgresRawSqlTag\[\];/);
});

test("signature impact exposes additional import paths", () => {
  const impact = readFileSync(join(packageRoot, "signature-impact-types.d.ts"), "utf8");
  assert.match(
    impact,
    /export interface SignatureImpactResult \{[^}]*affectedImports\?: string\[\];/,
  );
});

test("signature impact marks possible extension callers", () => {
  const impact = readFileSync(join(packageRoot, "signature-impact-types.d.ts"), "utf8");
  assert.match(impact, /export interface SignatureImpactCaller \{[^}]*possible\?: true;/);
});

test("signature impact exposes scoped unanalyzed files", () => {
  const impact = readFileSync(join(packageRoot, "signature-impact-types.d.ts"), "utf8");
  assert.match(impact, /export interface UnanalyzedFile \{\s*file: string;\s*reason: string;/);
  assert.match(impact, /unanalyzed: UnanalyzedFile\[\];/);
  assert.match(readFileSync(join(packageRoot, "types.d.ts"), "utf8"), /traversal-types/);
});

test("accepted statement bounds are an exported check report field", () => {
  const report = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  assert.match(report, /export interface AcceptedStatementBound \{/);
  assert.match(report, /acceptedBounds\?: AcceptedStatementBound\[\];/);
  assert.match(report, /rows: number;/);
  assert.match(report, /justification: string;/);
});

test("SQL verdict reports expose per-rule skipped statement counts", () => {
  const report = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  assert.match(report, /sqlSkippedStatements\?: Partial<Record<string, number>>;/);
});

test("check timings have named public types", () => {
  const report = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  const options = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");
  assert.match(report, /export interface CheckTiming \{/);
  assert.match(report, /timings\?: CheckTiming\[\]/);
  assert.match(options, /timings\?: boolean/);
});

test("per-item query configuration exports optional capped cursor exemption", () => {
  const declarations = readFileSync(join(packageRoot, "query-reached-per-item-types.d.ts"), "utf8");
  assert.match(declarations, /export interface QueryReachedPerItemOptions/);
  assert.match(declarations, /effects: string\[\];/);
  assert.match(declarations, /allow\?: QueryReachedPerItemAllowEntry\[\];/);
  assert.match(declarations, /exemptCappedCursorPageReads\?: boolean;/);
  assert.match(declarations, /checkRecursion\?: boolean;/);
  assert.match(declarations, /languages\?: string\[\];/);
  assert.match(declarations, /export interface QueryReachedPerItemAllowEntry/);
  assert.match(declarations, /file: string;/);
  assert.match(declarations, /function\?: string;/);
  assert.match(declarations, /callee\?: string;/);
  assert.match(declarations, /line\?: number;/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./query-reached-per-item-types";',
    ),
  );
});

test("retry idempotency options expose helpers, producers, and keys", () => {
  const declarations = readFileSync(
    join(packageRoot, "no-fresh-idempotency-key-in-retry-types.d.ts"),
    "utf8",
  );
  for (const name of [
    "RetryIdempotencyHelperTarget",
    "RetryIdempotencyModuleProducer",
    "RetryIdempotencyGlobalProducer",
    "NoFreshIdempotencyKeyInRetryOptions",
  ]) {
    assert.match(declarations, new RegExp(`export interface ${name}`));
  }
  assert.match(declarations, /export type RetryIdempotencyProducerTarget =/);
  assert.match(declarations, /retries: RetryIdempotencyHelperTarget\[\];/);
  assert.match(declarations, /producers: RetryIdempotencyProducerTarget\[\];/);
  assert.match(declarations, /keyFields\?: string\[\];/);
  assert.match(declarations, /keyHeaders\?: string\[\];/);
  assert.match(declarations, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/no-fresh-idempotency-key-in-retry-types";/,
  );
});

test("entrypoint effect barrier configuration has named public types", () => {
  const declarations = readFileSync(
    join(packageRoot, "entrypoint-effect-barrier-types.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface EntrypointEffectBarrierOptions/);
  assert.match(declarations, /entrypoints: string\[\];/);
  assert.match(declarations, /effects: string\[\];/);
  assert.match(declarations, /barriers: EntrypointEffectBarrierBarrier\[\];/);
  assert.match(declarations, /allow\?: EntrypointEffectBarrierAllowEntry\[\];/);
  assert.match(declarations, /export interface EntrypointEffectBarrierBarrier/);
  assert.match(declarations, /module: string;/);
  assert.match(declarations, /export: string;/);
  assert.match(declarations, /export interface EntrypointEffectBarrierAllowEntry/);
  assert.match(declarations, /file: string;/);
  assert.match(declarations, /function\?: string;/);
  assert.match(declarations, /callee\?: string;/);
  assert.match(declarations, /line\?: number;/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./entrypoint-effect-barrier-types";',
    ),
  );
});

test("runner policy exports configuration and label restrictions", () => {
  const declarations = readFileSync(
    join(packageRoot, "github-actions-runner-policy-types.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface GithubActionsRunnerLabelRestriction \{/);
  assert.match(declarations, /disallowServices\?: boolean;/);
  assert.match(declarations, /disallowedActionPrefixes\?: string\[\];/);
  assert.match(declarations, /export interface GithubActionsRunnerPolicyOptions \{/);
  assert.match(declarations, /allowedLabels\?: string\[\];/);
  assert.match(declarations, /requiredJobs\?: Record<string, string>;/);
  assert.match(declarations, /exactLabelJobs\?: Record<string, string\[\]>;/);
  assert.match(
    declarations,
    /restrictedLabels\?: Record<string, GithubActionsRunnerLabelRestriction>;/,
  );
  assert.match(declarations, /excludePaths\?: string\[\];/);
  assert.match(declarations, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/github-actions-runner-policy-types";/,
  );
});

test("container image policy exports its configuration options", () => {
  const declarations = readFileSync(join(packageRoot, "container-image-policy-types.d.ts"), "utf8");
  assert.match(declarations, /export interface ContainerImagePolicyOptions \{/);
  assert.match(declarations, /allowedRegistries: string\[\];/);
  assert.match(declarations, /requireDigest\?: boolean;/);
  assert.match(declarations, /allowedExpressions\?: string\[\];/);
  assert.match(declarations, /dockerfileGlobs\?: string\[\];/);
  assert.match(declarations, /excludePaths\?: string\[\];/);
  assert.match(declarations, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/container-image-policy-types";/,
  );
});

test("dependency license policy exports its configuration options", () => {
  const declarations = readFileSync(
    join(packageRoot, "dependency-license-policy-types.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface DependencyLicenseException \{/);
  assert.match(
    declarations,
    /export type DependencyLicenseInputFormat = "pnpm" \| "npm-query" \| "yarn-table" \| "cyclonedx";/,
  );
  assert.match(declarations, /export interface DependencyLicensePolicyOptions \{/);
  assert.match(declarations, /inputPath: string;/);
  assert.match(declarations, /inputFormat\?: DependencyLicenseInputFormat;/);
  assert.match(declarations, /deniedLicenseIds\?: string\[\];/);
  assert.match(declarations, /deniedLicensePrefixes\?: string\[\];/);
  assert.match(declarations, /licenseAliases\?: Record<string, string>;/);
  assert.match(declarations, /exceptions\?: DependencyLicenseException\[\];/);
  assert.match(declarations, /exactExceptionRequirements\?: boolean;/);
  assert.match(declarations, /allowDeprecatedLicenseIds\?: boolean;/);
  assert.match(declarations, /rejectCustomLicenseReferences\?: boolean;/);
  assert.match(declarations, /reportStaleExceptions\?: boolean;/);
  assert.match(declarations, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/dependency-license-policy-types";/,
  );
});

test("package json exact version policy exports its configuration options", () => {
  const declarations = readFileSync(
    join(packageRoot, "package-json-no-exact-versions-types.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface PackageJsonNoExactVersionsAllowedManifest \{/);
  assert.match(declarations, /manifest: string;/);
  assert.match(declarations, /packages: string\[\];/);
  assert.match(declarations, /export interface PackageJsonNoExactVersionsOptions \{/);
  assert.match(declarations, /allowedPackages\?: PackageJsonNoExactVersionsAllowedManifest\[\];/);
  assert.match(declarations, /excludePaths\?: string\[\];/);
  assert.match(declarations, /effort\?: Effort;/);
  assert.match(declarations, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/package-json-no-exact-versions-types";/,
  );
});

test("declared config exposes project auto-import declarations", () => {
  const types = readFileSync(join(packageRoot, "resolve-config-types.d.ts"), "utf8");
  assert.match(
    types,
    /export interface DeclaredProject extends DeclaredConfigObject \{[^}]*autoImportDeclarations\?: string\[\];/,
  );
  assert.match(types, /projects\?: Record<string, DeclaredProject>;/);
});

test("declared config exposes PostgreSQL runtime table declarations", () => {
  const declarations = readFileSync(join(packageRoot, "resolve-config-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface PostgresRuntimeTableDeclaration extends DeclaredConfigObject \{[^}]*pattern: string;[^}]*template: string;/s,
  );
  assert.match(declarations, /runtimeTables\?: PostgresRuntimeTableDeclaration\[\];/);
});

test("declared config exports its unused allow-entry policy", () => {
  const declarations = readFileSync(join(packageRoot, "resolve-config-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export type UnusedAllowEntryPolicy = "advise" \| "report" \| "ignore";/,
  );
  assert.match(
    declarations,
    /export interface DeclaredRule extends DeclaredConfigObject \{[^}]*?reportUnusedAllowEntries\?: UnusedAllowEntryPolicy;/,
  );
  assert.match(
    declarations,
    /export interface DeclaredConfig extends DeclaredConfigObject \{[^}]*?reportUnusedAllowEntries\?: UnusedAllowEntryPolicy;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/resolve-config-types";/,
  );
});

test("complexity exports its rule options and programmatic report types", () => {
  const types = readFileSync(join(packageRoot, "complexity-types.d.ts"), "utf8");
  assert.match(
    types,
    /export interface ComplexityRuleOptions \{[^}]*thresholds\?: ComplexityThreshold\[\];/,
  );
  assert.match(types, /export interface ComplexityFileOnlyThreshold \{[^}]*fileMax: number;/);
  assert.match(types, /export interface ComplexityFolderThreshold \{[^}]*fileMax\?: never;/);
  assert.match(
    types,
    /export interface ComplexityCombinedThreshold \{[^}]*max: number;[^}]*fileMax: number;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "crap-types.d.ts"), "utf8"),
    /thresholds\?: ComplexityFolderThreshold\[\];/,
  );
  assert.match(types, /export interface ComplexityRuleOptions \{[^}]*fileMax\?: number;/);
  assert.match(types, /export interface ComplexityRuleOptions \{[^}]*includeGenerated\?: boolean;/);
  assert.match(types, /export interface ComplexityOptions \{[^}]*includeGenerated\?: boolean;/);
  assert.match(types, /export interface ComplexityBaselineEntry/);
  assert.match(types, /export type ComplexityFileTotal = Omit<ComplexityBaselineEntry, "symbol">/);
  assert.match(types, /fileTotals\?: ComplexityFileTotal\[\];/);
  assert.match(types, /export interface ComplexityBaseline/);
  assert.match(types, /export interface FunctionComplexity/);
  assert.match(types, /export interface ComplexityOptions/);
  assert.match(types, /export interface ComplexityReport/);
  assert.match(types, /export interface ComplexityUnanalyzableFile/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./complexity-types";',
    ),
  );
  assert.ok(
    readFileSync(join(packageRoot, "index.d.ts"), "utf8").includes(
      'export * from "./index-complexity";',
    ),
  );
});

test("CSP allowed origins exports its configuration type", () => {
  const types = readFileSync(join(packageRoot, "csp-allowed-origins-types.d.ts"), "utf8");
  assert.match(types, /export interface CspAllowedOriginsOptions/);
  assert.match(types, /cspFiles: string\[\];/);
  assert.match(types, /selfOrigins\?: string\[\];/);
  assert.match(types, /unanalyzable\?: Unanalyzable;/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./csp-allowed-origins-types";',
    ),
  );
});

test("workspace-relative imports export their package pair configuration types", () => {
  const types = readFileSync(
    join(packageRoot, "cross-package-relative-imports-types.d.ts"),
    "utf8",
  );
  assert.match(
    types,
    /export interface WorkspaceRelativeImportAllowEntry \{\s*\/\*\*.*\*\/\s*importer: string;\s*\/\*\*.*\*\/\s*target: string;/,
  );
  assert.match(
    types,
    /export interface NoCrossPackageRelativeImportsOptions \{\s*allow\?: WorkspaceRelativeImportAllowEntry\[\];/,
  );
  assert.match(types, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/cross-package-relative-imports-types";/,
  );
});

test("Vitest default excludes exports its configuration type", () => {
  const types = readFileSync(join(packageRoot, "vitest-default-excludes-types.d.ts"), "utf8");
  assert.match(types, /export interface VitestDefaultExcludesOptions/);
  assert.match(types, /config\?: string;/);
  assert.match(types, /files\?: string\[\];/);
  assert.match(types, /requiredGlobs\?: string\[\];/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./vitest-default-excludes-types";',
    ),
  );
});

test("Vitest project property policy exports named configuration types", () => {
  const types = readFileSync(join(packageRoot, "vitest-project-policy-types.d.ts"), "utf8");
  assert.match(types, /export type VitestPropertyLiteral = string \| number \| boolean \| null;/);
  assert.match(types, /export type VitestPropertyLiteralKind = "number" \| "string" \| "boolean";/);
  assert.match(types, /export interface VitestDeclaredProjectPolicy/);
  assert.match(types, /forbiddenValues\?: Record<string, VitestPropertyLiteral\[\]>;/);
  assert.match(types, /forbidLiteralKinds\?: Record<string, VitestPropertyLiteralKind\[\]>;/);
  assert.match(types, /declared\?: VitestDeclaredProjectPolicy;/);
  const declared = types.match(/export interface VitestDeclaredProjectPolicy \{([^}]+)\}/)[1];
  assert.doesNotMatch(declared, /required/);
  assert.match(types, /export interface VitestPropertyParity/);
  assert.match(types, /properties: \[string, string\];/);
  assert.match(types, /compareRoot\?: boolean;/);
  assert.match(types, /export interface VitestProjectPolicyOptions/);
  assert.match(types, /config: string;/);
  assert.match(types, /helpers\?: string\[\];/);
  assert.match(types, /required\?: Record<string, VitestPropertyLiteral>;/);
  assert.match(types, /forbidden\?: string\[\];/);
  assert.match(types, /requiredExcludeGlobs\?: string\[\];/);
  assert.match(types, /parity\?: VitestPropertyParity\[\];/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./vitest-project-policy-types";',
    ),
  );
});

test("PostgreSQL executor options expose additive selection and final exclusions beside replacement", () => {
  for (const file of [
    "postgres-test-state-mutation-types.d.ts",
    "postgres-lock-written-rows-types.d.ts",
    "postgres-bounded-statements-types.d.ts",
    "postgres-query-annotation-types.d.ts",
    "executed-postgres-sql-types.d.ts",
    "postgres-mutable-sql-registry-types.d.ts",
    "postgres-json-relation-ids-types.d.ts",
    "postgres-grouping-not-aggregation-types.d.ts",
    "postgres-duplicate-keyed-lookups-types.d.ts",
    "postgres-idempotent-insert-types.d.ts",
    "postgres-indexed-predicates-types.d.ts",
    "postgres-uuid-predicate-types.d.ts",
    "postgres-unbounded-identifier-types.d.ts",
  ]) {
    const declarations = readFileSync(join(packageRoot, file), "utf8");
    assert.match(declarations, /executorNames\?: string\[\];/);
    assert.match(declarations, /extraExecutorNames\?: string\[\];/);
    assert.match(declarations, /excludeExecutorNames\?: string\[\];/);
  }
});

require("./api-tests/declarations-lock-written-rows");

test("catalog count options expose the baseline and named selectors", () => {
  const types = readFileSync(join(packageRoot, "postgres-catalog-counts-types.d.ts"), "utf8");
  assert.match(types, /export interface PostgresCatalogCountsOptions/);
  assert.match(types, /export type PostgresCatalogCountSqlShape/);
  assert.match(types, /export type PostgresCatalogCountSqlKey/);
  assert.match(types, /export type PostgresCatalogCountsBaseline/);
  assert.match(types, /schemaCatalogPath\?: string;/);
  assert.match(types, /sqlInclude\?: string\[\];/);
  assert.match(types, /baselineFile: string;/);
  assert.match(types, /select: PostgresCatalogCountSelector;/);
  assert.match(types, /shapes\?: PostgresCatalogCountShape\[\];/);
  const exports = readFileSync(join(packageRoot, "types.d.ts"), "utf8");
  assert.ok(exports.includes('export type * from "./postgres-catalog-counts-types";'));
});

test("column CHECK options export named predicates, requirements and exceptions", () => {
  const declarations = readFileSync(
    join(packageRoot, "postgres-column-check-constraints-types.d.ts"),
    "utf8",
  );
  for (const name of [
    "PostgresColumnCheckPredicate",
    "PostgresColumnCheckIntegerType",
    "PostgresColumnCheckRequirement",
    "PostgresColumnCheckAllowEntry",
    "PostgresColumnCheckConstraintsOptions",
  ]) {
    assert.match(declarations, new RegExp(`export (?:type|interface) ${name}\\b`));
  }
  assert.match(declarations, /require: PostgresColumnCheckPredicate;/);
  assert.match(declarations, /types: PostgresColumnCheckIntegerType\[\];/);
  assert.match(declarations, /column: string;/);
  assert.match(declarations, /reason: string;/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./postgres-column-check-constraints-types";',
    ),
  );
});

test("relational storage options export named type and column exception contracts", () => {
  const declarations = readFileSync(
    join(packageRoot, "postgres-relational-storage-types.d.ts"),
    "utf8",
  );
  for (const name of [
    "PostgresRelationalStorageTypeEntry",
    "PostgresRelationalStorageColumnEntry",
    "PostgresRelationalStoragePatternEntry",
    "PostgresRelationalStorageOptions",
  ]) {
    assert.match(declarations, new RegExp(`export interface ${name}\\b`));
  }
  assert.match(declarations, /export type PostgresRelationalStorageExceptionEntry\b/);
  assert.match(declarations, /schemaCatalogPath\?: string;/);
  assert.match(declarations, /allowedTypes\?: PostgresRelationalStorageTypeEntry\[\];/);
  assert.match(declarations, /encodedIdTypes\?: PostgresRelationalStorageTypeEntry\[\];/);
  assert.match(declarations, /encodedIdNamePatterns\?: PostgresRelationalStoragePatternEntry\[\];/);
  assert.match(declarations, /aliases\?: PostgresRelationalStorageExceptionEntry\[\];/);
  assert.match(declarations, /opaqueIds\?: PostgresRelationalStorageExceptionEntry\[\];/);
  assert.match(declarations, /opaqueJson\?: PostgresRelationalStorageExceptionEntry\[\];/);
  assert.match(declarations, /checkJson\?: boolean;/);
  assert.match(declarations, /checkSharedPrimaryKeys\?: boolean;/);
  assert.match(declarations, /sharedPrimaryKeys\?: PostgresRelationalStorageExceptionEntry\[\];/);
  assert.match(declarations, /checkCompositePrimaryKeys\?: boolean;/);
  assert.match(declarations, /checkGeneratedCompositePrimaryKeys\?: boolean;/);
  assert.match(
    declarations,
    /compositePrimaryKeys\?: PostgresRelationalStorageExceptionEntry\[\];/,
  );
  assert.match(declarations, /type: string;/);
  assert.match(declarations, /object: string;/);
  assert.match(declarations, /pattern: string;/);
  assert.match(declarations, /reason: string;/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./postgres-relational-storage-types";',
    ),
  );
});

test("polymorphic target options export named suffix and exception contracts", () => {
  const declarations = readFileSync(
    join(packageRoot, "postgres-polymorphic-target-types.d.ts"),
    "utf8",
  );
  for (const name of ["PostgresPolymorphicTargetAllowEntry", "PostgresPolymorphicTargetOptions"]) {
    assert.match(declarations, new RegExp(`export interface ${name}\\b`));
  }
  assert.match(declarations, /schemaCatalogPath\?: string;/);
  assert.match(declarations, /typeSuffix\?: string;/);
  assert.match(declarations, /idSuffix\?: string;/);
  assert.match(declarations, /allow\?: PostgresPolymorphicTargetAllowEntry\[\];/);
  assert.match(declarations, /column: string;/);
  assert.match(declarations, /reason: string;/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./postgres-polymorphic-target-types";',
    ),
  );
});

test("materialized-view shape options export their named allowance contracts", () => {
  const types = readFileSync(
    join(packageRoot, "postgres-materialized-view-shape-types.d.ts"),
    "utf8",
  );
  assert.match(types, /export interface PostgresMaterializedViewShapeOptions/);
  assert.doesNotMatch(types, /\bmode\??:/);
  assert.match(types, /sqlInclude\?: string\[\];/);
  assert.match(types, /schemaCatalogPath\?: string;/);
  assert.match(types, /minAdditionalIndexes\?: number;/);
  assert.match(types, /windowFunctions\?: string\[\];/);
  assert.match(types, /export interface PostgresMaterializedViewBaseTableAllowance/);
  assert.match(types, /allowBaseTables\?: PostgresMaterializedViewBaseTableAllowance\[\];/);
  assert.match(types, /export interface PostgresMaterializedViewShapeAllowEntry/);
  assert.match(types, /allow\?: PostgresMaterializedViewShapeAllowEntry\[\];/);
  const exports = readFileSync(join(packageRoot, "types.d.ts"), "utf8");
  assert.ok(exports.includes('export type * from "./postgres-materialized-view-shape-types";'));
});

test("table shape options export catalog comment evidence", () => {
  const types = readFileSync(join(packageRoot, "postgres-table-shape-types.d.ts"), "utf8");
  assert.match(types, /export interface PostgresTableShapeOptions/);
  assert.match(types, /schemaCatalogPath\?: string;/);
  assert.match(types, /export interface PostgresTableShapeGeneratedFrom/);
  assert.match(types, /export interface PostgresTableShape/);
  assert.match(types, /matchColumns\?: string\[\];/);
  assert.match(types, /matchColumnPattern\?: string;/);
  assert.match(types, /matchPrimaryKeyDefaultFunction\?: string;/);
  assert.match(types, /matchPrimaryKeyColumn\?: string;/);
  assert.match(types, /mode\?: "catalog" \| "source";/);
  assert.match(types, /allowedTypes\?: string\[\];/);
  assert.match(types, /forbiddenTypes\?: string\[\];/);
  const source = readFileSync(join(packageRoot, "postgres-source-types.d.ts"), "utf8");
  assert.match(source, /export type PostgresTableDeclaration = Extract<PostgresSqlStatement/);
  assert.match(source, /export interface PostgresTableInventory/);
  assert.match(
    source,
    /export function postgresTableInventory\(\s*sources: PostgresSqlSource\[\],?\s*\): Promise<PostgresTableInventory\[\]>;/,
  );
  assert.match(types, /storedColumnsOnly\?: boolean;/);
  assert.match(types, /names: string\[\];/);
  assert.match(types, /generatedFrom\?: PostgresTableShapeGeneratedFrom;/);
  assert.match(types, /matchDefaultOnlyRangePartition\?: boolean;/);
  const catalog = readFileSync(join(packageRoot, "postgres-catalog-types.d.ts"), "utf8");
  assert.match(catalog, /export type PostgresCompleteCatalogInput =/);
  assert.match(
    catalog,
    /export interface PostgresCatalogPhysicalPartition \{\s+key: string;[^}]*defaultOnly\?: boolean;[^}]*defaultLeafOnly\?: boolean;\s+\}/,
  );
  assert.match(catalog, /physicalPartition: PostgresCatalogPhysicalPartition \| null;/);
  assert.match(catalog, /physicalPartition\?: PostgresCatalogPhysicalPartition \| null;/);
  assert.match(types, /reportDuplicateColumnSets\?: boolean;/);
  assert.match(types, /commentReasonTokens\?: string\[\];/);
  assert.match(types, /reportUnreferencedObjects\?: boolean;/);
  assert.match(types, /reportWriteOnlyColumns\?: boolean;/);
  assert.match(types, /reportDiscriminantTriggers\?: boolean;/);
  assert.match(types, /reportDuplicateCountOwners\?: boolean;/);
  const exports = readFileSync(join(packageRoot, "types.d.ts"), "utf8");
  assert.ok(exports.includes('export type * from "./postgres-table-shape-types";'));
});

test("catalog views expose typed output columns and indexes", () => {
  const types = readFileSync(join(packageRoot, "postgres-catalog-types.d.ts"), "utf8");
  assert.match(
    types,
    /export interface PostgresCatalogView \{[^}]*columns\?: Record<string, PostgresCatalogViewColumn>;/,
  );
  assert.match(
    types,
    /export interface PostgresCatalogViewColumn \{[^}]*dataType: string;[^}]*ordinalPosition: number;/,
  );
  assert.match(
    types,
    /export interface PostgresCatalogView \{[^}]*indexes\?: Record<string, PostgresCatalogIndex>;/,
  );
});

test("catalog comparison overloads expose both operand identities", () => {
  const types = readFileSync(join(packageRoot, "postgres-catalog-types.d.ts"), "utf8");
  assert.match(types, /varcharComparisonOverloads\?: PostgresCatalogComparisonOverload\[\];/);
  assert.match(
    types,
    /export interface PostgresCatalogComparisonOverload \{[^}]*left: PostgresCatalogComparisonOperand;[^}]*right: PostgresCatalogComparisonOperand;/,
  );
  assert.match(
    types,
    /export interface PostgresCatalogComparisonOperand \{[^}]*schema: string;[^}]*name: string;/,
  );
});

test("catalog exports partition index and omitted leaf evidence", () => {
  const types = readFileSync(join(packageRoot, "postgres-catalog-types.d.ts"), "utf8");
  assert.match(types, /export interface PostgresCatalogIndex \{[^}]*attachedPartition\?: boolean;/);
  assert.match(
    types,
    /export interface PostgresCompleteCatalogTable [^{]*\{[^}]*omittedPartitionLeaves\?: number;/,
  );
  const exports = readFileSync(join(packageRoot, "types.d.ts"), "utf8");
  assert.ok(exports.includes('export * from "./postgres-catalog-types";'));
});

test("queue wait finding kinds are public without narrowing other queue findings", () => {
  const declarations = readFileSync(join(packageRoot, "queue-report-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export type QueueWaitFindingKind = "enqueue-and-wait" \| "enqueue-and-wait-declaration";/,
  );
  assert.match(declarations, /export interface QueueCheckFinding \{\s*kind: string;/);
  assert.match(
    readFileSync(join(packageRoot, "report-types.d.ts"), "utf8"),
    /export \* from "\.\/queue-report-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/report-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index.d.ts"), "utf8"),
    /export \* from "\.\/types";/,
  );
});

test("YAML merge uncertainty is declared in topology reports", () => {
  const topology = readFileSync(join(packageRoot, "workflow-topology-types.d.ts"), "utf8");
  assert.match(topology, /\| "unlocated-yaml-merge"/);
});

test("workflow topology policy exports the reusable workflow lock option", () => {
  const declarations = readFileSync(
    join(packageRoot, "workflow-topology-policy-types.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface WorkflowTopologyPolicyOptions \{/);
  assert.match(declarations, /forbidReusableWorkflowConcurrency\?: boolean;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/workflow-topology-policy-types";/,
  );
});

test("GitHub Actions no-poll-wait-job exports its option type", () => {
  const declarations = readFileSync(
    join(packageRoot, "github-actions-no-poll-wait-job-types.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface GithubActionsNoPollWaitJobOptions\b/);
  for (const field of ["pollCommands?: string[];", "ignoreForLoops?: boolean;"]) {
    assert.ok(declarations.includes(field), `missing ${field}`);
  }
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/github-actions-no-poll-wait-job-types";/,
  );
});

test("GitHub Actions env policy exports named option types", () => {
  const declarations = readFileSync(
    join(packageRoot, "github-actions-env-policy-types.d.ts"),
    "utf8",
  );
  for (const name of [
    "GithubActionsEnvPolicyValue",
    "GithubActionsEnvPolicyUnusedOptions",
    "GithubActionsEnvPolicyOptions",
  ]) {
    assert.match(declarations, new RegExp(`export (?:type|interface) ${name}\\b`));
  }
  for (const field of [
    "required?: Record<string, GithubActionsEnvPolicyValue>;",
    "forbidden?: string[];",
    "unused?: boolean | GithubActionsEnvPolicyUnusedOptions;",
    "allow?: string[];",
    "include?: string[];",
    "unanalyzable?: Unanalyzable;",
  ]) {
    assert.ok(declarations.includes(field), `missing ${field}`);
  }
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/github-actions-env-policy-types";/,
  );
});

test("GitHub Actions run command policy exports named option types", () => {
  const declarations = readFileSync(
    join(packageRoot, "github-actions-run-command-policy-types.d.ts"),
    "utf8",
  );
  for (const name of [
    "GithubActionsRunCommandArg",
    "GithubActionsRunCommandArgScope",
    "GithubActionsRunCommandForbiddenPattern",
    "GithubActionsRunCommandPolicy",
    "GithubActionsRunCommandRequireWrapper",
    "GithubActionsRunCommandPolicyOptions",
  ]) {
    assert.match(declarations, new RegExp(`export (?:type|interface) ${name}\\b`));
  }
  for (const field of [
    "command: string[];",
    "valueFlags?: string[];",
    "whenAnyArgs?: GithubActionsRunCommandArg[];",
    "unlessAnyArgs?: GithubActionsRunCommandArg[];",
    "requireArgs?: GithubActionsRunCommandArg[];",
    "requireAnyArgs?: GithubActionsRunCommandArg[];",
    "forbidArgPatterns?: GithubActionsRunCommandForbiddenPattern[];",
    "requireEnv?: string[];",
    "commands?: GithubActionsRunCommandPolicy[];",
    "shellFiles?: string[];",
    "unanalyzable?: Unanalyzable;",
    "command: string;",
    "except?: string[][];",
    "maxPerStep?: number;",
    "requireWrapper?: GithubActionsRunCommandRequireWrapper;",
  ]) {
    assert.ok(declarations.includes(field), `missing ${field}`);
  }
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/github-actions-run-command-policy-types";/,
  );
});

test("GitHub Actions docker host ports exports named option types", () => {
  const declarations = readFileSync(
    join(packageRoot, "github-actions-docker-host-ports-types.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface GithubActionsDockerHostPortsOptions\b/);
  assert.ok(
    declarations.includes("requireWorkspaceUser?: boolean;"),
    "missing requireWorkspaceUser?: boolean;",
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/github-actions-docker-host-ports-types";/,
  );
});

test("gh-api-argument-safety exports named option types", () => {
  const declarations = readFileSync(join(packageRoot, "gh-api-argument-safety-types.d.ts"), "utf8");
  assert.match(declarations, /export (?:type|interface) GhApiArgumentSafetyOptions\b/);
  for (const field of [
    "methodMessage?: string;",
    "shellQuotingMessage?: string;",
    "unanalyzable?: Unanalyzable;",
  ]) {
    assert.ok(declarations.includes(field), `missing ${field}`);
  }
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/gh-api-argument-safety-types";/,
  );
});

test("GitHub Actions workflow script paths and step timeout caps export named option types", () => {
  const scriptPaths = readFileSync(
    join(packageRoot, "github-actions-workflow-script-paths-types.d.ts"),
    "utf8",
  );
  for (const name of ["GithubActionsPathFilterEvent", "GithubActionsWorkflowScriptPathsOptions"]) {
    assert.match(scriptPaths, new RegExp(`export (?:type|interface) ${name}\\b`));
  }
  for (const field of [
    "scriptDirs?: string[];",
    "include?: string[];",
    "events?: GithubActionsPathFilterEvent[];",
    "unanalyzable?: Unanalyzable;",
  ]) {
    assert.ok(scriptPaths.includes(field), `missing ${field}`);
  }
  assert.match(scriptPaths, /import type \{ Unanalyzable \} from "\.\/traversal-types";/);
  const stepTimeouts = readFileSync(
    join(packageRoot, "github-actions-step-timeouts-types.d.ts"),
    "utf8",
  );
  for (const name of [
    "GithubActionsStepTimeoutsAllowEntry",
    "GithubActionsStepTimeoutsActionCap",
    "GithubActionsStepTimeoutsOptions",
  ]) {
    assert.match(stepTimeouts, new RegExp(`export interface ${name}\\b`));
  }
  for (const field of [
    "actionCaps?: GithubActionsStepTimeoutsActionCap[];",
    "onlyConfiguredActions?: boolean;",
    "unanalyzable?: Unanalyzable;",
  ]) {
    assert.ok(stepTimeouts.includes(field), `missing ${field}`);
  }
  assert.match(stepTimeouts, /import type \{ Unanalyzable \} from "\.\/traversal-types";/);
  const typesIndex = readFileSync(join(packageRoot, "types.d.ts"), "utf8");
  assert.match(typesIndex, /export type \* from "\.\/github-actions-workflow-script-paths-types";/);
  assert.match(typesIndex, /export type \* from "\.\/github-actions-step-timeouts-types";/);
});

test("changes diff and planner changes have exported public contracts", () => {
  const changes = readFileSync(join(packageRoot, "changes-types.d.ts"), "utf8");
  assert.match(changes, /export interface KeyChanges/);
  assert.match(changes, /export type FixtureAttributePaths = Record<string, string\[\]>/);
  assert.match(changes, /attributePaths\?: FixtureAttributePaths/);
  assert.match(changes, /assertPureJsonLoader\?: boolean;/);
  assert.match(changes, /export interface ChangesDiffOptions/);
  assert.match(changes, /export type ChangesReport/);
  assert.match(changes, /changedFiles\?: string\[\];/);
  assert.match(changes, /export function changesDiff/);
  assert.match(changes, /baseRoot: string/);
  assert.match(changes, /headRoot: string/);
  assert.match(changes, /schemaVersion: 1/);
  assert.match(readFileSync(join(packageRoot, "test-types.d.ts"), "utf8"), /changes\?: string/);
  assert.match(
    readFileSync(join(packageRoot, "index.d.ts"), "utf8"),
    /export \{ changesDiff \} from "\.\/changes-types"/,
  );
});

test("GitHub Actions pr-diff-range and workflow call bindings export named option types", () => {
  const prDiff = readFileSync(join(packageRoot, "github-actions-pr-diff-range-types.d.ts"), "utf8");
  assert.match(prDiff, /export type GithubActionsRevisionPair\b/);
  assert.match(prDiff, /export interface GithubActionsPrDiffRangeOptions \{/);
  for (const field of [
    "requireConsistentRevisionPairs?: boolean;",
    "revisionPairs?: GithubActionsRevisionPair[];",
    "unanalyzable?: Unanalyzable;",
    "baseEnv: string; headEnv: string",
    "baseInput: string; headInput: string",
    "baseFlag: string; headFlag: string",
  ]) {
    assert.ok(prDiff.includes(field), `missing ${field}`);
  }
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/github-actions-pr-diff-range-types";/,
  );

  const topology = readFileSync(join(packageRoot, "workflow-topology-policy-types.d.ts"), "utf8");
  assert.ok(
    topology.includes("requireExplicitWorkflowCallBindings?: boolean;"),
    "missing requireExplicitWorkflowCallBindings",
  );
  assert.ok(topology.includes("unanalyzable?: Unanalyzable;"), "missing unanalyzable");
});

test("required PR path filters export the workflow scope type", () => {
  const declarations = readFileSync(
    join(packageRoot, "github-actions-no-required-pr-path-filters-types.d.ts"),
    "utf8",
  );
  assert.match(declarations, /export interface GithubActionsNoRequiredPrPathFiltersOptions\b/);
  assert.match(declarations, /workflows: string\[\];/);
  assert.match(declarations, /unanalyzable\?: Unanalyzable;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/github-actions-no-required-pr-path-filters-types";/,
  );
});

test("CRAP exports its options and scopes", () => {
  const types = readFileSync(join(packageRoot, "crap-types.d.ts"), "utf8");
  assert.match(types, /export interface CrapRuleOptions/);
  assert.match(types, /lcovProviders\?: LcovProviders;/);
  assert.match(types, /export type CrapScope/);
  assert.match(types, /export type CrapUnknownCoverage = "unanalyzable" \| "complexity"/);
  assert.match(types, /unknownCoverage\?: CrapUnknownCoverage/);
  assert.match(types, /kind: "diff"; base: string/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/crap-types";/,
  );
});

test("test correspondence exports its configuration types", () => {
  const declarations = readFileSync(join(packageRoot, "test-correspondence-types.d.ts"), "utf8");
  assert.match(declarations, /export interface TestCorrespondenceOptions \{/);
  assert.match(declarations, /language\?: TestCorrespondenceLanguage;/);
  assert.match(declarations, /direction\?: TestCorrespondenceDirection;/);
  assert.match(declarations, /checks\?: TestCorrespondenceCheck\[\];/);
  assert.match(declarations, /sourceDirectories\?: string\[\];/);
  for (const language of [
    "python",
    "go",
    "ruby",
    "php",
    "java",
    "kotlin",
    "elixir",
    "dart",
    "swift",
    "csharp",
  ]) {
    assert.match(declarations, new RegExp(`"${language}"`));
  }
  assert.match(declarations, /baselineFile\?: string;/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/test-correspondence-types";/,
  );
});

test("check exports component test ID rule options", () => {
  const declarations = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface PlaywrightConsistentComponentAttributeOptions \{[^}]*canonicalAttribute\?: string;[^}]*selectorAttributes\?: string\[\];[^}]*unanalyzable\?: Unanalyzable;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/traversal-types";/,
  );
});

test("check rule selectors and skippedRules report types are publicly exported", () => {
  const traversal = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");
  assert.match(traversal, /export type CheckRuleGroup =/);
  assert.match(traversal, /export type CheckRuleRequirement = "schemaCatalogPath";/);
  assert.match(
    traversal,
    /export type CheckRuleSelector =\s+\| `group:\$\{CheckRuleGroup\}`\s+\| `requires:\$\{CheckRuleRequirement\}`\s+\| \(string & \{\}\);/,
  );
  assert.match(
    traversal,
    /export interface CheckOptions extends ProjectScopeOptions \{[\s\S]*?base\?: string;[\s\S]*?only\?: CheckRuleSelector\[\];[\s\S]*?skip\?: CheckRuleSelector\[\];/,
  );
  const report = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  assert.match(traversal, /export interface CheckOptions [^{]+\{[^}]*?files\?: string\[\];/);
  assert.match(report, /export interface CheckReport \{[^}]*?partial\?: true;/);
  const selection = readFileSync(join(packageRoot, "check-selection-types.d.ts"), "utf8");
  assert.ok(report.includes('export * from "./check-selection-types";'));
  assert.match(
    selection,
    /export type SkippedRuleReason =[\s\S]*?"matched-skip"[\s\S]*?"excluded-by-only"[\s\S]*?"requires-full-check"[\s\S]*?"outside-file-selection";/,
  );
  assert.match(
    selection,
    /export interface SkippedRule \{[\s\S]*?rule: string;[\s\S]*?reason: SkippedRuleReason;[\s\S]*?selector: string;[\s\S]*?applicationIndex\?: number;/,
  );
  assert.match(report, /skippedRules\?: SkippedRule\[\];/);
  assert.match(
    report,
    /export interface SkillPointer \{[\s\S]*?name: string;[\s\S]*?rules: string\[\];/,
  );
  assert.match(report, /skills\?: SkillPointer\[\];/);
  const analyzeProject = readFileSync(join(packageRoot, "analyze-project-types.d.ts"), "utf8");
  assert.match(
    analyzeProject,
    /export type BatchedCheckOptions =[\s\S]*?"base"[\s\S]*?"only"[\s\S]*?"skip"/,
  );
  assert.match(
    readFileSync(join(packageRoot, "report-types.d.ts"), "utf8"),
    /export \* from "\.\/check-report-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/traversal-types";/,
  );
});

test("check baseline has named public report types and an asynchronous writer", () => {
  const report = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  const baseline = readFileSync(join(packageRoot, "check-baseline-types.d.ts"), "utf8");
  const traversal = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");
  const index = readFileSync(join(packageRoot, "index.d.ts"), "utf8");
  assert.match(
    baseline,
    /export type CheckBaselineKind = "unanalyzable" \| "unproven-query" \| `advisory:\$\{string\}`/,
  );
  assert.match(
    readFileSync(join(packageRoot, "report-types.d.ts"), "utf8"),
    /export type \* from "\.\/check-baseline-types";/,
  );
  assert.match(report, /baselineRatchet\?: CheckBaselineReport;/);
  assert.match(baseline, /counts: Partial<Record<CheckBaselineKind, CheckBaselineCounts>>;/);
  assert.match(baseline, /new: CheckBaselineSite\[\];/);
  assert.match(baseline, /line\?: number;/);
  assert.match(baseline, /baselined: CheckBaselineSite\[\];/);
  assert.match(baseline, /exempted: CheckBaselineSite\[\];/);
  assert.match(baseline, /stale: CheckBaselineEntry\[\];/);
  assert.match(baseline, /analysisProfiles\?: string\[\];/);
  assert.match(
    baseline,
    /export interface CheckBaselineGrowth \{[\s\S]*?kind: CheckBaselineKind;[\s\S]*?previous: number;[\s\S]*?current: number;[\s\S]*?added: number;[\s\S]*?files: Record<string, number>;/,
  );
  assert.match(baseline, /growth\?: CheckBaselineGrowth\[\];/);
  assert.match(
    traversal,
    /export interface WriteCheckBaselineOptions extends CheckOptions \{[\s\S]*?files\?: never;[\s\S]*?allowGrowth\?: boolean;/,
  );
  assert.match(
    index,
    /export function writeCheckBaseline\(\s+options\?: WithInvocationOptions<WriteCheckBaselineOptions>,\s+\): Promise<WithInvocationResult<CheckReport>>;/,
  );
});

test("ImpactedChecksOptions publicly exports environment and skipAlways", () => {
  const declarations = readFileSync(join(packageRoot, "ci-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export type ImpactedChecksOptions = GitDiffRevisions & \{[\s\S]*?environment\?: string;[\s\S]*?genericOnly\?: boolean;[\s\S]*?skipAlways\?: boolean;/,
  );
});

test("ImpactedChecksReport publicly exports the skills field and its type", () => {
  const declarations = readFileSync(join(packageRoot, "ci-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface ImpactedChecksSkill \{[\s\S]*?name: string;[\s\S]*?files\?: string\[\];/,
  );
  assert.match(declarations, /skills\?: ImpactedChecksSkill\[\];/);
  assert.match(declarations, /warnings: TestPlanWarning\[\];/);
});

test("coverage-patch options expose aggregation, Git range and LCOV path controls", () => {
  const declaration = readFileSync(join(packageRoot, "coverage-patch-types.d.ts"), "utf8");
  assert.match(declaration, /export interface CoveragePatchRuleOptions \{/);
  assert.match(declaration, /export type CoveragePatchAggregate = "diff" \| "file";/);
  assert.match(declaration, /aggregate\?: CoveragePatchAggregate;/);
  assert.match(declaration, /export type LcovProvider = "bun" \| "vitest-v8";/);
  assert.match(declaration, /export type LcovProviders = Record<string, LcovProvider>;/);
  assert.match(
    declaration,
    /export type LcovProviderMode = "preserve-hits" \| "executable-lines";/,
  );
  assert.match(declaration, /lcovProviders\?: LcovProviders;/);
  assert.match(declaration, /lcovProviderMode\?: LcovProviderMode;/);
  assert.match(declaration, /head\?: string;/);
  assert.match(declaration, /ignoreWhitespaceEol\?: boolean;/);
  assert.match(declaration, /requireRecords\?: boolean;/);
  assert.match(declaration, /stripPrefixes\?: string\[\];/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/coverage-patch-types";/,
  );
});

test("catalog check options have named public declarations", () => {
  const types = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");
  assert.match(types, /export type CatalogConflicts = "warn" \| "error";/);
  assert.match(
    types,
    /export type CatalogConflictTreatment = "skip" \| "both" \| "sql" \| "database";/,
  );
  assert.match(types, /connectionEnv\?: string;/);
  assert.match(types, /catalogConflicts\?: CatalogConflicts;/);
  assert.match(types, /catalogConflictTreatment\?: CatalogConflictTreatment;/);
  const batch = readFileSync(join(packageRoot, "analyze-project-types.d.ts"), "utf8");
  for (const option of ["connectionEnv", "catalogConflicts", "catalogConflictTreatment"])
    assert.ok(batch.includes(`"${option}"`));
});

test("dynamodb-access-safety and analyzeDynamodb export named declarations", () => {
  const declarations = readFileSync(join(packageRoot, "dynamodb-types.d.ts"), "utf8");
  assert.ok(
    declarations.includes(
      'export type DynamoLanguage = "rust" | "typescript" | "go" | "python" | "csharp" | "swift";',
    ),
  );
  assert.match(declarations, /unresolvedSendLines\?: number\[\];/);
  for (const name of [
    "DynamoSchema",
    "DynamoScanAllowEntry",
    "DynamoTenantKeyPolicy",
    "DynamoTtlPolicy",
    "DynamodbAccessSafetyOptions",
    "DynamodbAnalyzeOptions",
    "DynamodbAnalyzeReport",
  ]) {
    assert.match(declarations, new RegExp(`export interface ${name}\\b`));
  }
  assert.match(declarations, /export type DynamoWarningPolicy = "advise" \| "report" \| "ignore";/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/dynamodb-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index.d.ts"), "utf8"),
    /export \* from "\.\/index-dynamodb";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index-dynamodb.d.ts"), "utf8"),
    /export function analyzeDynamodb\(/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index-dynamodb.d.ts"), "utf8"),
    /export function dynamodbBudgets\(/,
  );
  const budgetsTypes = readFileSync(join(packageRoot, "dynamodb-budgets-types.d.ts"), "utf8");
  for (const name of [
    "DynamoMetricEvent",
    "DynamoUsageTotals",
    "DynamoAccessPattern",
    "DynamoMetricsInput",
    "DynamoScenarioBudget",
    "DynamodbAccessBudgetsOptions",
    "DynamoScenarioSummary",
    "DynamoBudgetViolation",
    "DynamodbBudgetsOptions",
    "DynamodbBudgetsReport",
  ]) {
    assert.match(budgetsTypes, new RegExp(`export interface ${name}\\b`));
  }
  assert.match(budgetsTypes, /DynamoScenarioSummary extends DynamoUsageTotals/);
  assert.match(budgetsTypes, /accessPatterns: DynamoAccessPattern\[\];/);
  for (const field of [
    "requests",
    "pages",
    "retries",
    "evaluatedItems",
    "returnedItems",
    "visibleRows",
    "unboundedRetryFaults",
    "lostUpdates",
    "duplicateEffects",
  ]) {
    assert.ok(budgetsTypes.includes(`${field}: number | null;`));
  }
  for (const field of ["table", "index"]) {
    assert.ok(budgetsTypes.includes(`${field}?: string;`));
    assert.ok(budgetsTypes.includes(`${field}: string | null;`));
  }
});

test("swift query reports expose structured warnings", () => {
  const reportTypes = readFileSync(join(packageRoot, "report-types.d.ts"), "utf8");
  assert.match(
    reportTypes,
    /export interface SwiftWarning \{[^}]*type: "swift-xcode-incomplete" \| "swift-manifest-incomplete";[^}]*file: string;[^}]*line\?: number;[^}]*message: string;/s,
  );
  assert.match(
    reportTypes,
    /export interface SwiftImportersReport \{[^}]*importers: SwiftImporterRow\[\];[^}]*warnings: SwiftWarning\[\];/s,
  );
  assert.match(
    reportTypes,
    /export interface SwiftTestTargetsReport \{[^}]*testTargets: SwiftTestTargetRow\[\];[^}]*warnings: SwiftWarning\[\];/s,
  );
  const indexCiInfra = readFileSync(join(packageRoot, "index-ci-infra.d.ts"), "utf8");
  assert.match(
    indexCiInfra,
    /export function swiftImporters\([\s\S]*?Promise<WithInvocationResult<SwiftImportersReport>>;/,
  );
  assert.match(
    indexCiInfra,
    /export function swiftTestTargets\([\s\S]*?Promise<WithInvocationResult<SwiftTestTargetsReport>>;/,
  );
});

test("setup edge details preserve Vitest and Jest declaration names", () => {
  const declarations = readFileSync(join(packageRoot, "test-impact-types.d.ts"), "utf8");
  assert.ok(declarations.includes("field: VitestSetupField;"));
  assert.ok(
    declarations
      .replace(/\s+/g, " ")
      .includes(
        'export type VitestSetupField = | "setupFiles" | "setupFilesAfterEnv" | "globalSetup" | "globalTeardown" | "runner" | "environment" | "snapshotEnvironment" | "poolOptions.workers" | "cloudflareTest";',
      ),
  );
});

test("parsePostgresSql exports PostgresSqlDecodedBodySlice on PostgresSqlStatement", () => {
  const procedural = readFileSync(join(packageRoot, "postgres-procedural-types.d.ts"), "utf8");
  const source = readFileSync(join(packageRoot, "postgres-source-types.d.ts"), "utf8");
  assert.match(
    procedural,
    /export interface PostgresSqlDecodedBodySlice \{[^}]*span: PostgresSqlSpan;[^}]*sql: string;/s,
  );
  assert.match(procedural, /Absent on top-level statements/);
  assert.match(source, /decodedBody\?: PostgresSqlDecodedBodySlice;/);
  assert.match(source, /export type \* from "\.\/postgres-procedural-types";/);
});

test("effects and RSC expose optional source gaps", () => {
  const types = readFileSync(join(packageRoot, "named-query-types.d.ts"), "utf8");
  for (const name of ["EffectsReport", "RscCallersReport"]) {
    const fields = types.split(`export interface ${name} {`)[1].split("}")[0];
    assert.match(fields, /partial\?: true;/);
    assert.match(fields, /incompleteFiles\?: QueryIncompleteFile\[\];/);
  }
});

test("incomplete edits have typed graph and symbol diagnostics", () => {
  const symbols = readFileSync(join(packageRoot, "symbol-traversal-types.d.ts"), "utf8");
  assert.match(symbols, /namesNotListed\?: true;/);
  assert.match(symbols, /unanalyzed\?: .*UnanalyzedFile\[\];/);
  const diagnostics = readFileSync(join(packageRoot, "traversal-diagnostics.d.ts"), "utf8");
  assert.match(diagnostics, /"source-parse-error"/);
});

test(
  "incomplete edits preserve sibling symbols in both async APIs",
  {
    skip: !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node"),
  },
  async () => {
    const api = require("../index.js");
    for (const [folder, good, bad] of [
      ["broken", "hue.ts", "mix.ts"],
      ["javascript", "mist.js", "fog.js"],
    ]) {
      const root = join(packageRoot, "../../test-cases/codebase-analysis/incomplete-edits", folder);
      const files = [bad, good];
      const result = await api.symbols({ root, files });
      assert.deepEqual(
        result.files.map((file) => file.path),
        [good],
      );
      assert.deepEqual(
        result.unanalyzed.map((file) => file.file),
        [bad],
      );
      assert.match(result.unanalyzed[0].reason, /syntax error/);
      const batch = await api.analyzeProject({
        root,
        reports: [{ type: "symbols", id: "list", files }],
      });
      assert.deepEqual(batch.reports[0].result, result);
      await assert.rejects(api.symbols({ root, files: [bad] }), /syntax error/);
    }
  },
);

test(
  "incomplete edits use the import-only graph in both async APIs",
  {
    skip: !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node"),
  },
  async () => {
    const api = require("../index.js");
    for (const folder of ["clean", "broken", "recovered"]) {
      const root = join(packageRoot, "../../test-cases/codebase-analysis/incomplete-edits", folder);
      const options = { files: ["mix.ts"], relationships: ["import"] };
      const result = await api.dependencies({ root, ...options });
      const batch = await api.analyzeProject({
        root,
        reports: [{ type: "dependencies", id: "deps", ...options }],
      });
      assert.deepEqual(batch.reports[0].result, result);
      assert.deepEqual(
        result.files.map((file) => file.path),
        folder === "broken" ? [] : ["hue.ts"],
      );
      assert.deepEqual(
        result.diagnostics.map((item) => item.file),
        folder === "clean" ? [] : ["mix.ts"],
      );
    }
  },
);

test("Vitest working directory is optional on targets and impacted checks", () => {
  const types = readFileSync(join(packageRoot, "test-plan-result-types.d.ts"), "utf8");
  assert.match(types, /export interface TestExecutionTarget \{[^}]*cwd\?: string;/);
  const ci = readFileSync(join(packageRoot, "ci-types.d.ts"), "utf8");
  assert.match(ci, /export interface CheckCommand \{[^}]*cwd\?: string;/);
  assert.match(types, /export interface GroupedExecutionTarget \{[^}]*cwd\?: string;/);
});

test("Python runner settings are publicly named", () => {
  const types = readFileSync(join(packageRoot, "test-types.d.ts"), "utf8");
  assert.match(types, /export type PythonTestRunner = "pytest" \| "unittest" \| "django"/);
  assert.match(types, /export type PythonTestConfig =/);
  assert.match(types, /runner: "django"; settingsModule: string/);
});

test("check exposes grouped PostgreSQL rule IDs, cause and call span", () => {
  const types = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  const selection = readFileSync(join(packageRoot, "check-selection-types.d.ts"), "utf8");
  assert.match(types, /export \* from "\.\/check-selection-types";/);
  assert.match(selection, /export type AffectedRules = string\[\];/);
  assert.match(
    types,
    /export type QueryCause = "opaque-sql-tail" \| "invalid-sql" \| "sql-variants-truncated";/,
  );
  assert.match(
    types,
    /export interface RuleFinding \{[^}]*affectedRules\?: AffectedRules;[^}]*queryCause\?: QueryCause;[^}]*querySpan\?: \[number, number\];/,
  );
  assert.match(
    readFileSync(join(packageRoot, "report-types.d.ts"), "utf8"),
    /export \* from "\.\/check-report-types";/,
  );
});
