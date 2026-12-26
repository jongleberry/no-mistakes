<!-- Copied from docs/node-api/getting-started.md by scripts/skill-references.cjs. Edit the source, then run `node scripts/skill-references.cjs --write`. -->

# Getting started

The `no-mistakes` npm package exposes async functions backed by the same Rust
analysis as the CLI. Use it when an agent or tool needs repeated structured
queries without subprocess overhead.

`playwrightCheck` and `playwrightEdges` honor opt-in
[integration route coverage sources](../configuration/integration-route-coverage.md).
`resolveConfig` exposes those declarations as `routeCoverageSources`; the
exported `RouteCoverageSource`, `RouteCoverageHelper`, `RouteCoverageFramework`,
and `RouteCoverageAttribution` types describe the contract.

`resolveConfig` exposes configured HTTP clients as `playwright.httpClientHelpers`;
`HttpClientHelper` is exported for callers. See [HTTP client helpers](../configuration/tests.md#http-client-helpers).

Each `AnalyzeProjectReportEntry` carries an `AnalyzeProjectReportType`. Checking
`report.type` for `"effects"` or `"rscCallers"` narrows `report.result` to the same
`EffectsReport` or `RscCallersReport` returned by the standalone query. Other
report kinds keep an `unknown` result. The `AnalyzeProjectReport` interface
remains available for extensions.

````js
const {
  analyzeProject,
  dependents,
  importUsages,
  symbols,
  testsPlan,
  validateMermaidMarkdown,
  writePlanningImpactArtifacts,
} = require("no-mistakes");

(async () => {
  const impact = await dependents({
    root: process.cwd(),
    files: ["src/api.mts#handler"],
    tests: [
      "vitest",
      "dotnet",
      "swift",
      "python",
      "go",
      "cargo",
      "rails",
      "php",
      "java",
      "kotlin",
      "elixir",
      "dart",
      "jest",
    ],
  });

  const report = await analyzeProject({
    root: process.cwd(),
    reports: [
      { type: "importUsages", filters: ["src/**"] },
      {
        type: "dependents",
        root: "packages/api",
        tsconfig: "tsconfig.json",
        files: ["src/api.mts#handler"],
      },
      { type: "symbols", files: ["src/api.mts"], include: "both" },
      { type: "symbols", files: ["src/api.mts"], mode: "signature-impact", symbol: "handler" },
      { type: "reactUsages", target: "src/Button.tsx#Button", include: "stories,tests,props" },
      { type: "check", config: ".no-mistakes.yml" },
    ],
  });

  const mermaid = await validateMermaidMarkdown({
    content: "```mermaid\nflowchart LR\n  A --> B\n```",
    file: "docs/design.md",
  });

  console.log({ impact, report, mermaid });
})();
````

[Node/N-API guide](../node-api.md)
