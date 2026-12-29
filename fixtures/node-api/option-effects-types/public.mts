import {
  analyzeProject,
  check,
  infraOutputs,
  playwrightCheck,
  playwrightEdges,
  playwrightRelated,
  playwrightTests,
  queueCheck,
  queueEdges,
  queueRelated,
  queues,
  reactAnalyze,
  reactCheck,
  reactUsages,
  resolveConfig,
  serverContracts,
  serverRouteEdges,
  serverRouteList,
  serverRouteRelated,
  serverRoutes,
  symbols,
  testsComment,
  testsWhy,
} from "no-mistakes";
import type { SavedPlanInput, SymbolsOptions } from "no-mistakes";

const config = "explicit.yml";
const files: [string, ...string[]] = ["api/queue.ts"];
const roots = ["api/server.ts"];
const project = { root: ".", tsconfig: "tsconfig.json", config };

export function accepted(options: SymbolsOptions) {
  return [
    resolveConfig({ ...project, view: "resolved" }),
    check({ ...project }),
    check({ ...project, files }),
    reactAnalyze({ ...project }),
    symbols({ ...project, files }),
    queues({ config, filters: ["api/**"], timeout: 10 }),
    queueEdges({ config, files, roots, depth: 2 }),
    queueRelated({ config, files, direction: "both" }),
    queueCheck({ config, filters: ["api/**"], includeDiagnostics: true }),
    serverRoutes({ config, filters: ["api/**"] }),
    serverRouteList({ config, files, roots }),
    serverRouteEdges({ config, files, depth: 2 }),
    serverRouteRelated({ config, roots, direction: "deps" }),
    serverContracts({ config, files }),
    reactAnalyze({ config, files, targets: files }),
    reactAnalyze({ config, files, includeDiagnostics: true }),
    reactCheck({ config, files, assertNoFetch: true }),
    reactCheck({ config, files, includeDiagnostics: true }),
    reactUsages({ config, files, target: "web/button.tsx", include: "stories" }),
    playwrightCheck({ config, assertUniqueTestIds: true }),
    playwrightTests({ config, files }),
    playwrightRelated({ config, files }),
    symbols(options),
    symbols({ config, files, kinds: ["function"], include: "both" }),
    symbols({ config, files, mode: "signature-impact", symbol: "send" }),
    testsComment({ plan: "plan.json" }),
    analyzeProject({
      config,
      reports: [
        { type: "queueEdges", files, depth: 1 },
        { type: "serverRouteRelated", files: roots },
        { type: "reactAnalyze", files },
        { type: "reactAnalyze", files, includeDiagnostics: true },
        { type: "reactCheck", files, includeDiagnostics: true },
        { type: "infraOutputs", moduleDir: "infra" },
        { type: "check", effort: "low" },
      ],
    }),
  ];
}

export function rejected(plan: SavedPlanInput) {
  return [
    // @ts-expect-error `queues` reports the whole project.
    queues({ files }),
    // @ts-expect-error Only `queueRelated` has a direction.
    queueEdges({ files, direction: "deps" }),
    // @ts-expect-error `queueRelated` follows one edge.
    queueRelated({ files, depth: 1 }),
    // @ts-expect-error `queueCheck` checks the whole project.
    queueCheck({ files }),
    // @ts-expect-error `serverRoutes` reports the whole project.
    serverRoutes({ roots }),
    // @ts-expect-error A route list has no edges to follow.
    serverRouteList({ depth: 1 }),
    // @ts-expect-error Only `serverRouteRelated` has a direction.
    serverRouteEdges({ direction: "deps" }),
    // @ts-expect-error `serverRouteRelated` needs a path.
    serverRouteRelated({ config }),
    // @ts-expect-error A contract has no edges to follow.
    serverContracts({ depth: 1 }),
    // @ts-expect-error Only `reactCheck` takes `assertNoFetch`.
    reactAnalyze({ assertNoFetch: true }),
    // @ts-expect-error React reports have no depth.
    reactAnalyze({ files, depth: 1 }),
    // @ts-expect-error React reports take paths, not globs.
    reactCheck({ filters: ["web/**"] }),
    // @ts-expect-error `reactUsages` has no `includeDiagnostics`.
    reactUsages({ target: "web/button.tsx", includeDiagnostics: true }),
    // @ts-expect-error Only `check` has an effort.
    reactUsages({ target: "web/button.tsx", effort: "low" }),
    // @ts-expect-error `queueEdges` has no `includeDiagnostics`.
    queueEdges({ includeDiagnostics: true }),
    // @ts-expect-error `check` selects paths with files.
    check({ targets: files }),
    // @ts-expect-error The configuration does not depend on an effort.
    resolveConfig({ effort: "low" }),
    // @ts-expect-error `playwrightCheck` covers the whole project.
    playwrightCheck({ files }),
    // @ts-expect-error Only `playwrightCheck` asserts unique ids.
    playwrightEdges({ assertUniqueTestIds: true }),
    // @ts-expect-error An output has no resource address.
    infraOutputs({ moduleDir: "infra", address: "queue.mail" }),
    // @ts-expect-error List mode reports every symbol.
    symbols({ files, symbol: "send" }),
    // @ts-expect-error Signature impact follows one symbol.
    symbols({ files, mode: "signature-impact", symbol: "send", kinds: ["function"] }),
    // @ts-expect-error A saved plan is a path or a document.
    testsComment({ plan: "plan.json", planJson: "{}" }),
    // @ts-expect-error A saved plan is a path or a document.
    testsWhy({ test: "a.test.ts", plan: "plan.json", planJson: "{}" }),
    // @ts-expect-error `timings` belongs to a whole check run.
    analyzeProject({ reports: [{ type: "check", timings: true }] }),
    // @ts-expect-error A batched report has the options of its function.
    analyzeProject({ reports: [{ type: "reactAnalyze", depth: 1 }] }),
    testsComment(plan),
  ];
}
