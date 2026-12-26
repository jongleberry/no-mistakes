const {
  assert,
  assertFixturesCompile,
  join,
  planningFixturePath,
  readFileSync,
  repositoryRoot,
  test,
} = require("./context");
const { writePlanningImpactArtifacts } = require("../../planning-impact-artifacts");
const { decamelizePlanOptions } = require("../../planning-artifact-inputs");

const root = join(repositoryRoot, "test-cases/node-api/option-effects/fixture");

test("option types list the options that each function reads", { timeout: 20_000 }, () => {
  assertFixturesCompile(
    [join(repositoryRoot, "fixtures/node-api/option-effects-types/public.mts")],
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

test("writePlanningImpactArtifacts rejects an unknown option before it writes", async () => {
  const never = () => assert.fail("no analysis for a rejected request");
  await assert.rejects(
    writePlanningImpactArtifacts({ root, outputDirectory: root, relationships: [] }, never),
    /unknown field `relationships` for `writePlanningImpactArtifacts`, expected one of `root`/,
  );
});

test("a saved plan is a path or a document", async () => {
  const planJson = JSON.parse(readFileSync(planningFixturePath, "utf8"));
  await assert.rejects(
    decamelizePlanOptions({ plan: planningFixturePath, planJson }),
    /pass only one of `plan` and `planJson`/,
  );
  const document = (await decamelizePlanOptions({ planJson, plan: undefined })).planJson;
  assert.deepEqual((await decamelizePlanOptions({ plan: planningFixturePath })).planJson, document);
});
