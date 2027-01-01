const {
  assert,
  test,
  readFileSync,
  join,
  packageRoot,
  repositoryRoot,
  assertFixturesCompile,
} = require("./context");

test("react usages names the files it could not read", () => {
  const declarations = readFileSync(join(packageRoot, "react-report-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface ReactUsagesReport \{[\s\S]*?incompleteFiles\?: QueryIncompleteFile\[\];/,
  );
  assert.match(declarations, /target: \{[^}]*fetches\?: ReactFetchCall\[\] /);
  const projectDeclarations = readFileSync(join(packageRoot, "project-option-types.d.ts"), "utf8");
  assert.match(
    projectDeclarations,
    /export interface ReactAnalyzeOptions extends ProjectScopeOptions \{[\s\S]*?includeDiagnostics\?: boolean;/,
  );
  assert.match(
    projectDeclarations,
    /export interface ReactUsagesOptions extends ProjectScopeOptions \{/,
  );
  assert.doesNotMatch(
    projectDeclarations,
    /export interface ReactUsagesOptions extends ProjectScopeOptions \{[^}]*includeDiagnostics/,
  );
  const usages = readFileSync(join(packageRoot, "import-usage-types.d.ts"), "utf8");
  assert.match(usages, /warnings\?: ImportUsageWarning\[\];/);
});

// no-mistakes-timeout-reason: typechecks the public fixture through the TypeScript program API
test("reports name the files they could not read", { timeout: 20_000 }, () => {
  const fixture = join(repositoryRoot, "fixtures", "node-api", "incomplete-files", "public.mts");
  assertFixturesCompile([fixture], (ts) => ({
    noEmit: true,
    strict: true,
    skipLibCheck: true,
    types: [],
    target: ts.ScriptTarget.ESNext,
    module: ts.ModuleKind.NodeNext,
    moduleResolution: ts.ModuleResolutionKind.NodeNext,
  }));
});
