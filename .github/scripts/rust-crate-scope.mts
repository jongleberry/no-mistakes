// Crate-scoped Rust test selection from Cargo workspace manifests and reverse dependencies.
// See docs/development/ci-builds.md and issue #5247.

import { execFileSync } from "node:child_process";
import path from "node:path";
import {
  derivePathOwners,
  extraOwnersFromIndex,
  isWorkspaceWide,
  snapshotOwnersFromIndex,
} from "./rust-path-owners.mts";

const REPO_ROOT = path.resolve(import.meta.dirname, "../..");
const manifestCache = new Map();
const graphCache = new Map();
const singlePathLookupCount = new Map();

const CRATE_JOBS = [
  ["lockfile", ["no-mistakes-lockfile"]],
  ["actions-rules", ["no-mistakes-actions-engine", "no-mistakes-rules-actions"]],
  ["invocation", ["no-mistakes-invocation"]],
  ["complexity", ["no-mistakes-metrics", "no-mistakes-rules-quality"]],
  ["coverage", ["no-mistakes-coverage"]],
  [
    "postgres",
    [
      "no-mistakes-ts-analysis",
      "no-mistakes-postgres-sql",
      "no-mistakes-postgres-engine",
      "no-mistakes-postgres-rules",
    ],
  ],
  ["rule-kernel", ["no-mistakes-rule-kernel", "no-mistakes-config"]],
  ["queues-rules", ["no-mistakes-queue-engine", "no-mistakes-rules-queues"]],
  ["testing-rules", ["no-mistakes-testing-engine", "no-mistakes-rules-testing"]],
  ["playwright", ["no-mistakes-playwright"]],
  ["impacted-checks", ["no-mistakes-impacted-checks"]],
  ["tsconfig-gate", ["no-mistakes-rules-tsconfig-gate"]],
  ["workflow-topology", ["no-mistakes-workflow-topology"]],
  ["dynamodb", ["no-mistakes-dynamodb-engine"]],
  ["napi", ["no-mistakes-napi"]],
  ["ts-facts", ["no-mistakes-ts-facts"]],
].map(([scope, crates]) => ({
  scope,
  job: scope === "napi" ? "napi-tests" : "crate-tests",
  stepId: scope === "napi" ? null : scope,
  output: `rust-${scope}`,
  env: `${scope.toUpperCase().replaceAll("-", "_")}_REQUIRED`,
  crates,
}));

// Lint-only snippet trees under the saved-input folders; every other non-input path is off the allowlist.
const RUST_INDEPENDENT_PREFIXES = ["test-cases/eslint-snippets/"];

const PYTHON_GRAPH_SCRIPT = [
  "import json, pathlib, sys, tomllib",
  "root = pathlib.Path(sys.argv[1])",
  "ws = tomllib.loads((root / 'Cargo.toml').read_text('utf-8')).get('workspace', {})",
  "ws_deps = ws.get('dependencies', {})",
  "members, names = [], set()",
  "for rel in ws.get('members', []):",
  "    if any(ch in rel for ch in '*?['): raise ValueError(f'glob member unsupported: {rel}')",
  "    norm = rel.strip('/')",
  "    m = tomllib.loads((root / norm / 'Cargo.toml').read_text('utf-8'))",
  "    name, deps = m['package']['name'], set()",
  "    for table in [m, *m.get('target', {}).values()]:",
  "        if not isinstance(table, dict): continue",
  "        for sec_name in ('dependencies', 'dev-dependencies', 'build-dependencies'):",
  "            sec = table.get(sec_name)",
  "            if not isinstance(sec, dict): continue",
  "            for k, spec in sec.items():",
  "                pkg = spec.get('package') if isinstance(spec, dict) else None",
  "                if isinstance(pkg, str): deps.add(pkg)",
  "                elif isinstance(spec, dict) and spec.get('workspace') is True:",
  "                    ws_spec = ws_deps.get(k)",
  "                    deps.add(ws_spec['package'] if isinstance(ws_spec, dict) and isinstance(ws_spec.get('package'), str) else k)",
  "                else: deps.add(k)",
  "    members.append({'name': name, 'dir': norm, 'deps': sorted(deps)})",
  "    names.add(name)",
  "for member in members: member['deps'] = [d for d in member['deps'] if d in names]",
  "print(json.dumps({'members': members}))",
].join("\n");

function buildGraph(members) {
  const names = new Set(members.map(({ name }) => name));
  const reverseDeps = new Map([...names].map((name) => [name, new Set()]));
  for (const member of members) {
    for (const dep of member.deps) {
      if (reverseDeps.has(dep)) reverseDeps.get(dep).add(member.name);
    }
  }
  const sortedMembers = [...members].sort(
    (a, b) => b.dir.length - a.dir.length || a.name.localeCompare(b.name),
  );
  return { members: sortedMembers, names, reverseDeps };
}

function loadWorkspaceManifests(repoRoot = REPO_ROOT, { refresh = false } = {}) {
  const resolvedRoot = path.resolve(repoRoot);
  if (!refresh && manifestCache.has(resolvedRoot)) return manifestCache.get(resolvedRoot);
  const stdout = execFileSync("python3", ["-c", PYTHON_GRAPH_SCRIPT, repoRoot], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    timeout: 10_000,
  });
  const parsed = JSON.parse(stdout);
  if (!Array.isArray(parsed.members) || parsed.members.length === 0) {
    throw new Error("Expected at least one Cargo workspace member");
  }
  const graph = buildGraph(parsed.members);
  graph.repoRoot = resolvedRoot;
  manifestCache.set(resolvedRoot, graph);
  return graph;
}

function loadWorkspaceGraph(repoRoot = REPO_ROOT) {
  const resolvedRoot = path.resolve(repoRoot);
  const base = loadWorkspaceManifests(resolvedRoot, { refresh: true });
  const graph = {
    ...base,
    pathOwners: derivePathOwners(resolvedRoot, base, expandReverseDeps),
  };
  graphCache.set(resolvedRoot, graph);
  return graph;
}

function getCachedGraph(repoRoot = REPO_ROOT) {
  const key = path.resolve(repoRoot);
  if (!graphCache.has(key)) {
    graphCache.set(key, loadWorkspaceGraph(repoRoot));
  }
  return graphCache.get(key);
}

function isAlwaysAllCratesPath(normalized) {
  return isWorkspaceWide(normalized) || normalized.startsWith("crates/no-mistakes/fixtures/");
}

function getGraphForPaths(repoRoot, targetPaths) {
  const resolvedRoot = path.resolve(repoRoot);
  if (graphCache.has(resolvedRoot)) return graphCache.get(resolvedRoot);
  const base = loadWorkspaceManifests(resolvedRoot);
  if (targetPaths.some(isAlwaysAllCratesPath)) return base;
  return {
    ...base,
    pathOwners: derivePathOwners(resolvedRoot, base, expandReverseDeps, { targetPaths }),
  };
}

function expandReverseDeps(initialCrates, graph) {
  const selected = new Set();
  const queue = [...initialCrates];
  while (queue.length > 0) {
    const crate = queue.pop();
    if (selected.has(crate)) continue;
    selected.add(crate);
    for (const dependent of graph.reverseDeps.get(crate) ?? []) {
      if (!selected.has(dependent)) queue.push(dependent);
    }
  }
  return selected;
}

function isRustIndependentPath(filePath) {
  return RUST_INDEPENDENT_PREFIXES.some((prefix) => filePath.startsWith(prefix));
}

function normalizePath(filePath) {
  return String(filePath).replace(/\\/g, "/").replace(/^\.\//, "");
}

function getGraphForSingleLookup(repoRoot, normalized) {
  const key = path.resolve(repoRoot);
  if (graphCache.has(key)) return graphCache.get(key);
  const count = (singlePathLookupCount.get(key) ?? 0) + 1;
  singlePathLookupCount.set(key, count);
  if (count > 1) return getCachedGraph(repoRoot);
  return getGraphForPaths(repoRoot, [normalized]);
}

function extraOwnersForPath(filePath, repoRoot = REPO_ROOT) {
  const normalized = normalizePath(filePath);
  if (isAlwaysAllCratesPath(normalized)) return [];
  return extraOwnersFromIndex(getGraphForSingleLookup(repoRoot, normalized).pathOwners, normalized);
}

function snapshotOwnersForPath(filePath, repoRoot = REPO_ROOT) {
  const normalized = normalizePath(filePath);
  return snapshotOwnersFromIndex(
    getGraphForSingleLookup(repoRoot, normalized).pathOwners,
    normalized,
  );
}

function ownersForPath(filePath, graph) {
  const normalized = normalizePath(filePath);
  if (isAlwaysAllCratesPath(normalized)) return null;

  const extra = graph.pathOwners ? extraOwnersFromIndex(graph.pathOwners, normalized) : [];
  if (extra.length > 0) return extra;

  for (const member of graph.members) {
    if (normalized === member.dir || normalized.startsWith(`${member.dir}/`)) return [member.name];
  }
  return null;
}

function allJobs(value) {
  return Object.fromEntries(CRATE_JOBS.map(({ output }) => [output, value]));
}

function selectRustCrates(changes, { triggersRust, repoRoot = REPO_ROOT, graph } = {}) {
  if (typeof triggersRust !== "function") throw new Error("Expected triggersRust predicate");
  if (changes.length === 0)
    return { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) };

  let inputs;
  let workspaceGraph = graph;
  const direct = new Set();
  try {
    inputs = changes.filter(({ path: filePath }) => triggersRust(filePath));
    if (inputs.length === 0) {
      return { rust: false, all: false, selectedCrates: new Set(), jobs: allJobs(false) };
    }
    if (!workspaceGraph) {
      workspaceGraph = getGraphForPaths(
        repoRoot,
        inputs.map(({ path: filePath }) => normalizePath(filePath)),
      );
    }
    for (const { path: filePath } of inputs) {
      const owners = ownersForPath(filePath, workspaceGraph);
      if (
        !owners ||
        owners.length === 0 ||
        owners.some((owner) => !workspaceGraph.names.has(owner))
      ) {
        const selectedCrates = new Set(workspaceGraph.names);
        return { rust: true, all: true, selectedCrates, jobs: allJobs(true) };
      }
      for (const owner of owners) direct.add(owner);
    }
  } catch (error) {
    console.error(
      `Could not load the Cargo workspace graph; selecting all crates: ${error.stderr?.trim() || error.message}`,
    );
    return { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) };
  }

  const selectedCrates = expandReverseDeps(direct, workspaceGraph);
  const jobs = Object.fromEntries(
    CRATE_JOBS.map(({ output, crates }) => [
      output,
      crates.some((crate) => !workspaceGraph.names.has(crate) || selectedCrates.has(crate)),
    ]),
  );
  return { rust: true, all: false, direct, selectedCrates, jobs };
}

function formatScopeOutputs(selection) {
  const lines = CRATE_JOBS.map(({ output }) => `${output}=${selection.jobs[output]}`);
  const packages = selection.all ? null : [...selection.selectedCrates].sort();
  return [
    `rust=${selection.rust}`,
    `rust-coverage-packages=${JSON.stringify(packages)}`,
    ...lines,
    "",
  ].join("\n");
}

function parseCoveragePackages(value = "null") {
  const packages = JSON.parse(value);
  if (packages === null) return null;
  if (
    !Array.isArray(packages) ||
    packages.length === 0 ||
    packages.some((name) => typeof name !== "string" || !/^[a-zA-Z0-9][a-zA-Z0-9_-]*$/.test(name))
  ) {
    throw new Error("Expected null or a nonempty list of Cargo package names for coverage");
  }
  return packages;
}

export {
  CRATE_JOBS,
  allJobs,
  buildGraph,
  expandReverseDeps,
  extraOwnersForPath,
  formatScopeOutputs,
  getGraphForPaths,
  loadWorkspaceGraph,
  isRustIndependentPath,
  ownersForPath,
  parseCoveragePackages,
  selectRustCrates,
  snapshotOwnersForPath,
};
