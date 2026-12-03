// Crate-scoped Rust test selection from Cargo workspace manifests and reverse dependencies.
// See docs/development/ci-builds.md and issue #5247.

const { execFileSync } = require("node:child_process");
const path = require("node:path");

const REPO_ROOT = path.resolve(__dirname, "../..");

const CRATE_JOBS = [
  ["lockfile-tests", "rust-lockfile", "LOCKFILE_REQUIRED", ["no-mistakes-lockfile"]],
  ["invocation-tests", "rust-invocation", "INVOCATION_REQUIRED", ["no-mistakes-invocation"]],
  [
    "complexity-tests",
    "rust-complexity",
    "COMPLEXITY_REQUIRED",
    ["no-mistakes-metrics", "no-mistakes-rules-quality"],
  ],
  ["coverage-tests", "rust-coverage", "COVERAGE_REQUIRED", ["no-mistakes-coverage"]],
].map(([job, output, env, crates]) => ({ job, output, env, crates }));

const SHARED_CRATE_PREFIXES = ["crates/no-mistakes/fixtures/"];

// Cross-crate #[path] includes and crate-owned saved fixture trees (prefix matches end with "/").
// Any other fixtures/ or test-cases/ path fails open to all crates.
const EXTRA_PATH_OWNERS = [
  ["crates/no-mistakes/tests/common/saved_fixture.rs", ["no-mistakes", "no-mistakes-invocation"]],
  ["fixtures/lockfile/", ["no-mistakes-lockfile"]],
  ["fixtures/rules/pnpm12-issue-1035/", ["no-mistakes-lockfile"]],
  ["fixtures/test-plan/pnpm-impact/", ["no-mistakes-lockfile"]],
  ["fixtures/test-plan/swift-resolved/fixture/", ["no-mistakes-lockfile"]],
  ["test-cases/lockfile/", ["no-mistakes-lockfile"]],
  ["test-cases/keyed-diff/", ["no-mistakes-lockfile"]],
  ["fixtures/invocation/", ["no-mistakes-invocation"]],
  ["fixtures/coverage/", ["no-mistakes-coverage"]],
  ["fixtures/metrics/complexity/", ["no-mistakes-metrics", "no-mistakes-rule-kernel"]],
  ["fixtures/metrics/crap/", ["no-mistakes-rules-quality"]],
  [
    "fixtures/metrics/duplication/",
    ["no-mistakes-metrics", "no-mistakes-rules-quality", "no-mistakes-ts-facts"],
  ],
  ["test-cases/rules/complexity/", ["no-mistakes-rules-quality", "no-mistakes"]],
];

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

function loadWorkspaceGraph(repoRoot = REPO_ROOT) {
  const stdout = execFileSync("python3", ["-c", PYTHON_GRAPH_SCRIPT, repoRoot], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    timeout: 10_000,
  });
  const parsed = JSON.parse(stdout);
  if (!Array.isArray(parsed.members) || parsed.members.length === 0) {
    throw new Error("Expected at least one Cargo workspace member");
  }
  return buildGraph(parsed.members);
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

function ownersForPath(filePath, graph) {
  const normalized = String(filePath).replace(/\\/g, "/").replace(/^\.\//, "");
  if (SHARED_CRATE_PREFIXES.some((prefix) => normalized.startsWith(prefix))) return null;

  const extra = new Set();
  for (const [pattern, crates] of EXTRA_PATH_OWNERS) {
    const matched = pattern.endsWith("/") ? normalized.startsWith(pattern) : normalized === pattern;
    if (matched) for (const crate of crates) extra.add(crate);
  }
  if (extra.size > 0) return [...extra];

  for (const member of graph.members) {
    if (normalized === member.dir || normalized.startsWith(`${member.dir}/`)) return [member.name];
  }
  return null;
}

function allJobs(value) {
  return Object.fromEntries(CRATE_JOBS.map(({ output }) => [output, value]));
}

function selectRustCrates(
  changes,
  { triggersRust, repoRoot = REPO_ROOT, graph, includeCratePaths = false } = {},
) {
  if (typeof triggersRust !== "function") throw new Error("Expected triggersRust predicate");
  if (changes.length === 0)
    return { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) };
  const inputs = includeCratePaths
    ? changes
    : changes.filter(({ path: filePath }) => triggersRust(filePath));
  if (inputs.length === 0) {
    return { rust: false, all: false, selectedCrates: new Set(), jobs: allJobs(false) };
  }

  let workspaceGraph = graph;
  if (!workspaceGraph) {
    try {
      workspaceGraph = loadWorkspaceGraph(repoRoot);
    } catch (error) {
      console.error(
        `Could not load the Cargo workspace graph; selecting all crates: ${error.message}`,
      );
      return { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) };
    }
  }

  const direct = new Set();
  for (const { path: filePath } of inputs) {
    const owners = ownersForPath(filePath, workspaceGraph);
    if (
      includeCratePaths &&
      !owners &&
      !triggersRust(filePath) &&
      !SHARED_CRATE_PREFIXES.some((prefix) => filePath.startsWith(prefix))
    ) {
      continue;
    }
    if (
      !owners ||
      owners.length === 0 ||
      owners.some((owner) => !workspaceGraph.names.has(owner))
    ) {
      return {
        rust: true,
        all: true,
        selectedCrates: new Set(workspaceGraph.names),
        jobs: allJobs(true),
      };
    }
    for (const owner of owners) direct.add(owner);
  }
  if (direct.size === 0) {
    return { rust: false, all: false, selectedCrates: new Set(), jobs: allJobs(false) };
  }

  const selectedCrates = expandReverseDeps(direct, workspaceGraph);
  const jobs = Object.fromEntries(
    CRATE_JOBS.map(({ output, crates }) => [
      output,
      crates.some((crate) => !workspaceGraph.names.has(crate) || selectedCrates.has(crate)),
    ]),
  );
  return { rust: true, all: false, selectedCrates, jobs };
}

function formatScopeOutputs(selection) {
  return [
    `rust=${selection.rust}`,
    ...CRATE_JOBS.map(({ output }) => `${output}=${selection.jobs[output]}`),
    "",
  ].join("\n");
}

module.exports = {
  CRATE_JOBS,
  EXTRA_PATH_OWNERS,
  SHARED_CRATE_PREFIXES,
  allJobs,
  buildGraph,
  expandReverseDeps,
  formatScopeOutputs,
  loadWorkspaceGraph,
  ownersForPath,
  selectRustCrates,
};
