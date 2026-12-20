import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { join, dirname } from "node:path";
import timings from "./fixtures/rust-coverage-timings.json" with { type: "json" };

const compare = (a, b) => (a === b ? 0 : a < b ? -1 : 1);
const escape = (value) => value.replace(/[\\^$.*+?()[\]{}|/]/g, "\\$&");

function isActiveTestCase(test, filtered = false) {
  if (test.ignored) return false;
  const status = test["filter-match"]?.status;
  return filtered ? status === "matches" : status !== "mismatch";
}

function shards(inventory, count, weights, fallback, filtered = false) {
  const cases = Object.entries(inventory["rust-suites"]).flatMap(([binary, suite]) =>
    Object.entries(suite.testcases)
      .filter(([, test]) => isActiveTestCase(test, filtered))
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

function checkTimingKeys(inventory, weights, packages) {
  const stale = Object.keys(weights).filter((id) => {
    const separator = id.indexOf(" ");
    if (separator <= 0 || separator === id.length - 1) return true;
    const binary = id.slice(0, separator);
    if (packages && !packages.includes(binary.split("::")[0])) return false;
    const suite = inventory["rust-suites"][binary];
    return !suite || !Object.hasOwn(suite.testcases, id.slice(separator + 1));
  });
  if (stale.length)
    throw new Error(
      "Update stale keys in .github/scripts/fixtures/rust-coverage-timings.json:\n" +
        stale.join("\n"),
    );
}

function listedRunArgs(archive, build, index, count, env, bucket, run = spawnSync) {
  const planFilter = build.group ? env.CARGO_TEST_PLAN_FILTER?.trim() || "" : "";
  const listArgs = [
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
  ];
  if (planFilter) listArgs.push("--filterset", planFilter);
  const result = run("cargo", listArgs, { env, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 });
  if (result.error) throw result.error;
  if (result.status !== 0)
    throw new Error("Could not list archived coverage tests: " + result.stderr);
  const inventory = JSON.parse(result.stdout);
  const metadata = [
    "--binaries-metadata",
    join(build.target, "nextest/binaries-metadata.json"),
    "--cargo-metadata",
    join(build.target, "nextest/cargo-metadata.json"),
    "--workspace-remap",
    build.workspace,
    "--target-dir-remap",
    build.target,
  ];
  if (!build.group) {
    checkTimingKeys(inventory, timings.lib, build.packages);
    checkTimingKeys(inventory, timings.integration, build.packages);
    return [...metadata, "--partition", bucket];
  }
  const weights = timings[build.group];
  const filtered = Boolean(planFilter);
  if (!filtered) checkTimingKeys(inventory, weights, build.packages);
  const fallback = build.group === "lib" ? 40 : 250;
  let shardCount = +count;
  if (filtered) {
    const activeCount = Object.values(inventory["rust-suites"]).reduce(
      (sum, suite) =>
        sum + Object.values(suite.testcases).filter((test) => isActiveTestCase(test, true)).length,
      0,
    );
    if (activeCount === 0 || +index > activeCount) return null;
    shardCount = Math.min(activeCount, +count);
  }
  const plan = shards(inventory, shardCount, weights, fallback, filtered);
  const shard = plan[+index - 1];
  console.log(
    "Coverage shard estimated " + shard.cost + " ms across " + shard.cases.length + " tests",
  );
  const ids = shard.cases.map((item) => item.id).sort();
  console.log(
    "Coverage inventory SHA256",
    createHash("sha256").update(JSON.stringify(ids)).digest("hex"),
  );
  return ["--profile", "coverage", ...metadata, ...filterArgs(shard.cases)];
}

export { isActiveTestCase, shards, filterArgs, checkTimingKeys, listedRunArgs };
