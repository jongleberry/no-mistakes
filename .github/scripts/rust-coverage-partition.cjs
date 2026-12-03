const { spawnSync } = require("node:child_process");
const { join, dirname } = require("node:path");
const timings = require("./fixtures/rust-coverage-timings.json");

const compare = (a, b) => (a === b ? 0 : a < b ? -1 : 1);
const escape = (value) => value.replace(/[\\^$.*+?()[\]{}|/]/g, "\\$&");

function shards(inventory, count, weights, fallback) {
  const cases = Object.entries(inventory["rust-suites"]).flatMap(([binary, suite]) =>
    Object.entries(suite.testcases)
      .filter(([, test]) => !test.ignored)
      .map(([name]) => {
        const id = binary + " " + name;
        return { binary, name, id, cost: weights[id] ?? fallback };
      }),
  );
  if (cases.length < count) throw new Error("Too few Rust coverage tests for the shard count");
  cases.sort((a, b) => b.cost - a.cost || compare(a.id, b.id));

  const plan = Array.from({ length: count }, () => ({ cost: 0, cases: [] }));
  for (const item of cases) {
    const shard = plan.reduce((first, next) => (next.cost < first.cost ? next : first));
    shard.cases.push(item);
    shard.cost += item.cost;
  }
  return plan;
}

function filterArgs(cases) {
  const byBinary = new Map();
  for (const { binary, name } of cases) {
    if (!/^[\w.:+/-]+$/.test(binary)) throw new Error("Unexpected nextest binary ID: " + binary);
    if (!byBinary.has(binary)) byBinary.set(binary, []);
    byBinary.get(binary).push(escape(name));
  }
  const args = [];
  for (const [binary, names] of byBinary) {
    for (let start = 0; start < names.length; start += 100) {
      const pattern = names.slice(start, start + 100).join("|");
      args.push("--filterset", "binary_id(=" + binary + ") & test(/^(?:" + pattern + ")$/)");
    }
  }
  return args;
}

function weightedRunArgs(archive, build, index, count, env) {
  const result = spawnSync(
    "cargo",
    [
      "nextest",
      "list",
      "--archive-file",
      archive,
      "--extract-to",
      dirname(build.target),
      "--workspace-remap",
      build.workspace,
      "--ignore-default-filter",
      "--message-format",
      "json",
    ],
    { env, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 },
  );
  if (result.error) throw result.error;
  if (result.status !== 0)
    throw new Error("Could not list archived coverage tests: " + result.stderr);
  const fallback = build.group === "lib" ? 40 : 250;
  const plan = shards(JSON.parse(result.stdout), +count, timings[build.group], fallback);
  const shard = plan[+index - 1];
  console.log(
    "Coverage shard estimated " + shard.cost + " ms across " + shard.cases.length + " tests",
  );
  return [
    "--profile",
    "coverage",
    "--binaries-metadata",
    join(build.target, "nextest/binaries-metadata.json"),
    "--cargo-metadata",
    join(build.target, "nextest/cargo-metadata.json"),
    "--workspace-remap",
    build.workspace,
    "--target-dir-remap",
    build.target,
    ...filterArgs(shard.cases),
  ];
}

module.exports = { shards, filterArgs, weightedRunArgs };
