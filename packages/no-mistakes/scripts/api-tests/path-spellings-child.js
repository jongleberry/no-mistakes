// Run by path-spellings-native.js in the fixture folder, because `.` and a
// missing root depend on the working directory. Prints one JSON report.
const { basename } = require("node:path");
const api = require("../../index.js");

const cwd = process.cwd();
const ROOTS = [undefined, ".", "./", `../${basename(cwd)}`, `${cwd}/`];
const sqlTags = [{ module: "@example/db", name: "sql" }];

// [function, options, text that the result must contain]
const ROOT_CALLS = [
  ["analyzeDynamodb", {}, "files"],
  ["analyzeProject", { reports: [{ type: "dependents", files: ["src/b.ts"] }] }, "src/a.ts"],
  ["analyzeTypeScriptModules", { files: ["src/a.ts"] }, "src/a.ts"],
  ["callSites", { file: "src/b.ts", exportName: "sendMail" }, "src/a.ts"],
  ["check", {}, "forbidden-dependencies"],
  ["ciEnv", { var: "MODE" }, "ci.yml"],
  ["ciImpact", { files: [".github/workflows/ci.yml"] }, "ci.yml"],
  ["ciTopology", {}, "ci.yml"],
  ["complexity", { files: ["src/a.ts"] }, "src/a.ts"],
  ["dataPw", { value: "buy" }, "components/button.tsx"],
  ["deadExports", { file: "src/a.ts" }, "notify"],
  ["dependencies", { files: ["src/a.ts"] }, "src/b.ts"],
  ["dependents", { files: ["src/b.ts"] }, "src/a.ts"],
  ["dynamodbBudgets", { metricsPaths: ["metrics.json"] }, "list-orders"],
  ["effects", { kind: "email", entry: "src/a.test.ts" }, "src/a.ts"],
  ["exportsOf", { file: "src/a.ts" }, "notify"],
  ["fetches", { targets: ["app/page.tsx"] }, "/api/orders"],
  ["flow", { target: "src/b.ts" }, '"from":"src/a.ts"'],
  ["impactedChecks", { changedFiles: ["src/b.ts"] }, "src/a.test.ts"],
  ["importers", { file: "src/b.ts" }, "src/a.ts"],
  ["importUsages", { files: ["src/a.ts"] }, '"path":"src/a.ts"'],
  ["importUsages", {}, '"path":"src/a.ts"'],
  ["infraOutputs", { moduleDir: "infra" }, "queue_url"],
  ["infraResourceRefs", { address: "aws_sqs_queue.mail" }, "infra/main.tf"],
  ["infraTestFor", { tfFile: "infra/main.tf" }, "[]"],
  ["lockfileDiff", { base: "HEAD" }, "[]"],
  ["playwrightCheck", {}, "/orders"],
  ["playwrightEdges", {}, "[]"],
  ["playwrightRelated", { files: ["app/orders/page.tsx"] }, "[]"],
  ["playwrightTests", {}, "[]"],
  ["postgresLockInventory", {}, "src/lock.ts"],
  ["queueCheck", {}, ""],
  ["queueEdges", {}, "api/queue.ts#welcome"],
  ["queueRelated", { files: ["api/queue.ts"] }, "api/queue.ts#welcome"],
  ["queues", {}, "welcome"],
  ["reactAnalyze", {}, "components/button.tsx"],
  ["reactCheck", { assertNoFetch: true }, "components/button.tsx"],
  ["reactUsages", { target: "components/button.tsx" }, "app/page.tsx"],
  ["registryExtension", { registryFile: "api/server.ts" }, "api/server.ts"],
  ["related", { files: ["src/b.ts"] }, "src/a.ts"],
  ["resolveCheck", { files: ["src/a.ts"] }, "src/a.ts"],
  ["resolveConfig", {}, "routeRoot"],
  ["rscCallers", { component: "components/button.tsx" }, "app/page.tsx"],
  ["serverContracts", {}, ""],
  ["serverRouteEdges", {}, "/api/orders"],
  ["serverRouteList", {}, "/api/orders"],
  ["serverRouteRelated", { files: ["api/server.ts"] }, "/api/orders"],
  ["serverRoutes", {}, "/api/orders"],
  ["sqlRelations", { files: ["src/a.ts"], sqlTags }, "relations"],
  [
    "staticCallProperties",
    { files: ["api/queue.ts"], callees: [{ name: "Queue" }], properties: ["x"] },
    "calls",
  ],
  ["stringLiterals", { files: ["api/queue.ts"], pattern: "welcome" }, "welcome"],
  ["swiftImporters", { file: "Sources/Core/Money.swift" }, "Sources/App/Main.swift"],
  ["swiftTestTargets", { file: "Sources/Core/Money.swift" }, "CoreTests"],
  ["symbols", { files: ["src/a.ts"], include: "both" }, "src/b.ts"],
  ["testsImpact", { entrypoints: ["src/b.ts"] }, "src/a.test.ts"],
  [
    "testsPlan",
    { fullSuiteThreshold: "off", framework: "vitest", changedFiles: ["src/b.ts"] },
    "src/a.test.ts",
  ],
  ["testsTargets", { framework: "vitest", files: ["src/a.test.ts"] }, "vitest.config.ts"],
  ["testsWhy", { test: "src/a.test.ts", changed: "src/b.ts" }, "src/a.ts"],
];

// [function, option, value, text that the result must contain]
const FILE_CALLS = [
  ["queueEdges", "files", "api/queue.ts", "api/queue.ts#welcome"],
  ["queueRelated", "files", "api/queue.ts", "api/queue.ts#welcome"],
  ["queueRelated", "files", "api/queue.ts#welcome", "api/queue.ts"],
  ["serverRouteList", "files", "api/server.ts", "/api/orders"],
  ["serverRouteEdges", "roots", "api/server.ts", "/api/orders"],
  ["serverRouteRelated", "roots", "api/server.ts", "/api/orders"],
  ["reactAnalyze", "targets", "components/button.tsx", "Button"],
  ["reactAnalyze", "targets", "components/*.tsx", "Button"],
  ["reactCheck", "targets", "components/button.tsx", "components/button.tsx"],
  ["dataPw", "scan", "components", "components/button.tsx"],
  ["serverContracts", "roots", "src/client.ts", "src/client.ts"],
];

const text = (value) => JSON.stringify(value).replaceAll(cwd, "<root>");

async function result(name, options, call = api[name]) {
  try {
    return text(await call(options));
  } catch (error) {
    return `error: ${error.message.replaceAll(cwd, "<root>")}`;
  }
}

const batched = (type) => async (options) => {
  const { reports } = await api.analyzeProject({ root: cwd, reports: [{ type, ...options }] });
  return reports[0].result;
};

async function main() {
  const problems = [];
  const compare = (label, actual, expected) => {
    if (actual !== expected) problems.push({ label, actual, expected });
  };
  for (const [name, options, contains] of ROOT_CALLS) {
    const expected = await result(name, { ...options, root: cwd });
    if (expected.startsWith("error:") || !expected.includes(contains)) {
      problems.push({ label: `${name} ${text(options)}`, actual: expected, expected: contains });
    }
    for (const root of ROOTS) {
      const actual = await result(name, root === undefined ? options : { ...options, root });
      compare(`${name} ${text(options)} with root ${text(root ?? null)}`, actual, expected);
    }
  }
  for (const [name, option, file, contains] of FILE_CALLS) {
    const fixed = {
      root: cwd,
      ...(name === "dataPw" && { value: "buy" }),
      ...(name === "reactCheck" && { assertNoFetch: true }),
    };
    const expected = await result(name, { ...fixed, [option]: [file] });
    if (!expected.includes(contains)) {
      problems.push({ label: `${name} ${file}`, actual: expected, expected: contains });
    }
    for (const spelling of [`./${file}`, `../${basename(cwd)}/${file}`, `${cwd}/${file}`]) {
      const options = { ...fixed, [option]: [spelling] };
      compare(`${name} ${text(spelling)}`, await result(name, options), expected);
      const { root: _root, ...report } = options;
      compare(
        `${name} ${text(spelling)} in a batch`,
        await result(name, report, batched(name)),
        expected,
      );
    }
  }
  process.stdout.write(JSON.stringify({ problems, calls: ROOT_CALLS.map(([name]) => name) }));
}

main();
