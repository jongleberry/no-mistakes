// Crate-scoped Rust test selection from Cargo workspace manifests and reverse dependencies.
// See docs/development/ci-builds.md and issue #5247.

const { execFileSync } = require("node:child_process");
const path = require("node:path");

const REPO_ROOT = path.resolve(__dirname, "../..");
const SNAPSHOT_DIR = "crates/no-mistakes/tests/common/snapshots";

const CRATE_JOBS = [
  ["lockfile", ["no-mistakes-lockfile"]],
  ["actions-rules", ["no-mistakes-rules-actions"]],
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
  ["rule-kernel", ["no-mistakes-rule-kernel"]],
  ["queues-rules", ["no-mistakes-rules-queues"]],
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

// Cross-crate insta outputs whose owning tests live outside the snapshot's package.
const INSTA_SNAPSHOT_PATH_OWNERS = [
  [`${SNAPSHOT_DIR}/postgres_positional_suffixes_direct.snap`, ["no-mistakes-postgres-engine"]],
  [
    `${SNAPSHOT_DIR}/postgres_positional_suffixes_parameterized.snap`,
    ["no-mistakes-postgres-engine"],
  ],
];

// Cross-crate #[path] includes and crate-owned saved fixture trees (prefix matches end with "/").
// Any other fixtures/ or test-cases/ path fails open to all crates.
const EXTRA_PATH_OWNERS = [
  ...INSTA_SNAPSHOT_PATH_OWNERS,
  [".github/scripts/rust-markdown-inputs.txt", ["no-mistakes"]],
  ["docs/cli/diagnostics.md", ["no-mistakes"]],
  ["fixtures/postgres/erased-visit/walk.sql", ["no-mistakes-postgres-sql"]],
  ["fixtures/performance/postgres-annotations/src/entry-00.mts", ["no-mistakes-napi"]],
  ["crates/no-mistakes/tests/common/saved_fixture.rs", ["no-mistakes", "no-mistakes-invocation"]],
  ["test-cases/rules/github-actions-action-input-policy/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-checkout-credentials/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-composite-step-schema/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-docker-host-ports/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-download-integrity/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-action-timeout-pair/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-cache-key-policy/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-cache-setup-policy/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-env-policy/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-job-permissions/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-job-timeouts/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-local-action-checkout/", ["no-mistakes-rules-actions"]],
  [
    "test-cases/rules/github-actions-no-insta-snapshot-updates/",
    ["no-mistakes-rules-actions"],
  ],
  ["test-cases/rules/github-actions-no-poll-wait-job/", ["no-mistakes-rules-actions"]],
  [
    "test-cases/rules/github-actions-no-required-pr-path-filters/",
    ["no-mistakes-rules-actions"],
  ],
  ["test-cases/rules/github-actions-max-inline-script-lines/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-pinned-hash/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-pr-diff-range/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-run-command-policy/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-script-expressions/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-step-timeouts/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-test-timeout-literals/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-vitest-project-selection/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/github-actions-workflow-script-paths/", ["no-mistakes-rules-actions"]],
  ["test-cases/rules/shell-compatibility/", ["no-mistakes-rules-actions"]],
  ["fixtures/shell-compatibility/", ["no-mistakes-rules-actions"]],
  ["fixtures/lockfile/", ["no-mistakes-lockfile"]],
  ["fixtures/rules/pnpm12-issue-1035/", ["no-mistakes-lockfile"]],
  ["fixtures/test-plan/pnpm-impact/", ["no-mistakes-lockfile"]],
  ["fixtures/test-plan/swift-resolved/fixture/", ["no-mistakes-lockfile"]],
  ["test-cases/lockfile/", ["no-mistakes-lockfile"]],
  ["test-cases/keyed-diff/", ["no-mistakes-lockfile"]],
  ["test-cases/eslint-snippets/fixture/executor-append-chain/", ["no-mistakes"]],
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

function isRustIndependentPath(filePath) {
  return RUST_INDEPENDENT_PREFIXES.some((prefix) => filePath.startsWith(prefix));
}

function ownersForPatterns(patterns, filePath) {
  return patterns.flatMap(([pattern, crates]) =>
    (pattern.endsWith("/") ? filePath.startsWith(pattern) : filePath === pattern) ? crates : [],
  );
}

function extraOwnersForPath(filePath) {
  return ownersForPatterns(EXTRA_PATH_OWNERS, filePath);
}

function snapshotOwnersForPath(filePath) {
  return ownersForPatterns(INSTA_SNAPSHOT_PATH_OWNERS, filePath);
}

function ownersForPath(filePath, graph) {
  const normalized = String(filePath).replace(/\\/g, "/").replace(/^\.\//, "");
  if (normalized.startsWith("crates/no-mistakes/fixtures/")) return null;

  const extra = extraOwnersForPath(normalized);
  if (extra.length > 0) return [...new Set(extra)];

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
  const inputs = changes.filter(({ path: filePath }) => triggersRust(filePath));
  if (inputs.length === 0) {
    return { rust: false, all: false, selectedCrates: new Set(), jobs: allJobs(false) };
  }

  let workspaceGraph = graph;
  if (!workspaceGraph) {
    try {
      workspaceGraph = loadWorkspaceGraph(repoRoot);
    } catch (error) {
      console.error(
        `Could not load the Cargo workspace graph; selecting all crates: ${error.stderr?.trim() || error.message}`,
      );
      return { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) };
    }
  }

  const direct = new Set();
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

module.exports = {
  CRATE_JOBS,
  allJobs,
  buildGraph,
  expandReverseDeps,
  extraOwnersForPath,
  formatScopeOutputs,
  loadWorkspaceGraph,
  isRustIndependentPath,
  ownersForPath,
  parseCoveragePackages,
  selectRustCrates,
  snapshotOwnersForPath,
};
