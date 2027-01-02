const {
  assert,
  test,
  readFileSync,
  join,
  packageRoot,
  repositoryRoot,
  assertFixturesCompile,
} = require("./context");

test(
  "timeout policy public type contracts compile without losing option fields",
  { timeout: 20_000 },
  () => {
    assertFixturesCompile(
      [join(repositoryRoot, "fixtures", "test-timeout-policy", "type-contracts", "public.mts")],
      (ts) => ({
        noEmit: true,
        strict: true,
        skipLibCheck: true,
        types: [],
        target: ts.ScriptTarget.ESNext,
        module: ts.ModuleKind.NodeNext,
        moduleResolution: ts.ModuleResolutionKind.NodeNext,
        baseUrl: repositoryRoot,
        paths: {
          "no-mistakes/test-timeout-policy": [
            "packages/no-mistakes/test-timeout-policy/index.d.mts",
          ],
          "no-mistakes/test-timeout-policy/plugin": [
            "packages/no-mistakes/test-timeout-policy/plugin.d.mts",
          ],
        },
        ignoreDeprecations: "6.0",
      }),
    );
  },
);

test("active progress exposes named public snapshot contracts and a live-only polling API", () => {
  const declarations = readFileSync(join(packageRoot, "invocation-types.d.ts"), "utf8");
  assert.match(declarations, /diagnosticsId\?: string/);
  for (const name of ["ActiveTimingSpan", "CompletedTimingSpan", "DiagnosticsProgressSnapshot"]) {
    assert.match(declarations, new RegExp(`export interface ${name}`));
  }
  for (const field of ["startedMs", "elapsedMs", "startedSpans", "completedSpans"]) {
    assert.match(declarations, new RegExp(`${field}: number`));
  }
  assert.match(declarations, /active: ActiveTimingSpan\[\]/);
  assert.match(declarations, /completed: CompletedTimingSpan\[\]/);
  const index = readFileSync(join(packageRoot, "index.d.ts"), "utf8");
  assert.match(index, /export \* from "\.\/types"/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/invocation-types"/,
  );
  assert.match(declarations, /export function diagnosticsSnapshot\(/);
  assert.match(declarations, /DiagnosticsProgressSnapshot \| null/);
});

test("Cargo warning declarations retain exported structured warning contracts", () => {
  const declarations = readFileSync(join(packageRoot, "test-plan-result-types.d.ts"), "utf8");
  assert.match(declarations, /export interface TestPlanWarning \{[^}]*dotnet-msbuild-fallback/);
  assert.match(declarations, /export interface TestPlanWarning \{[^}]*unreadable-markdown/);
  assert.match(declarations, /export interface TestPlanWarning \{[^}]*angular-config-unreadable/);
  assert.match(declarations, /export interface TestPlanWarning \{[^}]*angular-build-unresolved/);
  assert.match(declarations, /export interface TestPlanWarning \{[^}]*playwright-project-missing/);
  assert.match(declarations, /export interface TestPlanWarning \{[^}]*cargo-bench-skipped/);
  assert.match(declarations, /export interface TestTargetWarning \{/);
  assert.match(declarations, /cargo-target-unresolved/);
});

test("effects alternatives expose a named optional public evidence type", () => {
  const named = readFileSync(join(packageRoot, "named-query-types.d.ts"), "utf8");
  assert.match(
    named,
    /export interface EffectCallAlternative \{\s+callee: string;\s+category\?: string;/,
  );
  assert.match(named, /alternatives\?: EffectCallAlternative\[\];/);
  assert.match(named, /export interface EffectCallSite/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/named-query-types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index.d.ts"), "utf8"),
    /export \* from "\.\/types";/,
  );
  assert.match(
    readFileSync(join(packageRoot, "index-ci-infra.d.ts"), "utf8"),
    /effects\(\s*options: WithInvocationOptions<EffectsOptions>,?\s*\): Promise<WithInvocationResult<EffectsReport>>/,
  );
});

test("Swift forbidden-call options expose declaration selectors and dispatch policy", () => {
  const declarations = readFileSync(join(packageRoot, "forbidden-call-types.d.ts"), "utf8");
  assert.match(declarations, /export interface ForbiddenCallSwiftOptions \{\s+swift: true;/);
  assert.match(declarations, /roots: ForbiddenCallSwiftRoot\[\];/);
  assert.match(declarations, /targets\?: ForbiddenCallSwiftFunction\[\];/);
  assert.match(declarations, /function: \{ file: string; symbol: string \};/);
  assert.match(declarations, /invocations\?: \("call" \| "construct"\)\[\];/);
  assert.match(declarations, /unknownCalls\?: "finding" \| "ignore";/);
  assert.match(declarations, /unanalyzable\?: Unanalyzable;/);
});

test("forbidden-call predicates export bounded literal and unknown-policy declarations", () => {
  const declarations = readFileSync(join(packageRoot, "forbidden-call-types.d.ts"), "utf8");
  for (const name of [
    "ForbiddenCallArgumentLiteral",
    "ForbiddenCallUnknownArguments",
    "ForbiddenCallArgumentPredicate",
  ]) {
    assert.match(declarations, new RegExp(`export type ${name} =`));
  }
  assert.match(declarations, /export interface ForbiddenCallCallbackSelector/);
  assert.match(declarations, /export interface ForbiddenCallCallbackRoot/);
  assert.match(declarations, /callbackOf: ForbiddenCallCallbackSelector/);
  assert.match(declarations, /export interface ForbiddenCallArgumentConditions/);
  assert.match(declarations, /"finding" \| "ignore"/);
  assert.match(declarations, /arrayIncludes: ForbiddenCallArgumentLiteral/);
  assert.match(declarations, /arrayExcludes: ForbiddenCallArgumentLiteral/);
  assert.match(declarations, /property\?: string/);
  assert.match(readFileSync(join(packageRoot, "index.d.ts"), "utf8"), /export \* from "\.\/types"/);
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/forbidden-call-types"/,
  );
});

test("analysis object result metadata compiles while pure and array APIs stay unchanged", () => {
  assertFixturesCompile(
    [join(repositoryRoot, "fixtures/node-api/jobs-pool-result-types/public.mts")],
    (ts) => ({
      noEmit: true,
      strict: true,
      skipLibCheck: true,
      types: [],
      target: ts.ScriptTarget.ESNext,
      module: ts.ModuleKind.NodeNext,
      moduleResolution: ts.ModuleResolutionKind.NodeNext,
    }),
  );
  const declarations = readFileSync(join(packageRoot, "invocation-types.d.ts"), "utf8");
  assert.match(declarations, /export interface InvocationResultMetadata/);
  assert.match(declarations, /export type WithInvocationResult<T>/);
});

test("the no-mistakes package entry compiles with declaration checking enabled", () => {
  const { createRequire } = require("node:module");
  const ts = createRequire(require.resolve("@storybook/react"))("typescript");
  const fixture = join(repositoryRoot, "fixtures/node-api/strict-package-entry/tsconfig.json");
  const config = ts.readConfigFile(fixture, ts.sys.readFile);
  assert.equal(config.error, undefined);
  const parsed = ts.parseJsonConfigFileContent(config.config, ts.sys, join(fixture, ".."));
  const program = ts.createProgram(parsed.fileNames, parsed.options);
  const diagnostics = [...parsed.errors, ...ts.getPreEmitDiagnostics(program)];
  assert.deepEqual(
    diagnostics.map((diagnostic) => ts.flattenDiagnosticMessageText(diagnostic.messageText, "\n")),
    [],
  );
});

test("JSON asset key reasons expose a named impact detail", () => {
  const declarations = readFileSync(join(packageRoot, "test-impact-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface JsonAssetKeyImpactEdgeDetail \{\s+type: "json-asset-key";[\s\S]*?keys: string\[\];/,
  );
  assert.match(declarations, /\| JsonAssetKeyImpactEdgeDetail;/);
  const plan = readFileSync(join(packageRoot, "test-types.d.ts"), "utf8");
  assert.match(plan, /export type \* from "\.\/test-impact-types"/);
  assert.match(
    readFileSync(join(packageRoot, "test-plan-result-types.d.ts"), "utf8"),
    /json-asset-key-fallback/,
  );
});

test("duplication exposes the generated file override", () => {
  const declarations = readFileSync(join(packageRoot, "duplication-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface DuplicationRuleOptions \{[^}]*includeGenerated\?: boolean;/,
  );
});

test("react-no-nested-buttons-and-links exposes opt-in interactive descendant option", () => {
  const declarations = readFileSync(
    join(packageRoot, "react-no-nested-buttons-and-links-types.d.ts"),
    "utf8",
  );
  assert.match(
    declarations,
    /export interface ReactNoNestedButtonsAndLinksOptions \{[^}]*checkInteractiveDescendants\?: boolean;[^}]*unanalyzable\?: Unanalyzable;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/react-no-nested-buttons-and-links-types";/,
  );
});
