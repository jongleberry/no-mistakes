const assert = require("node:assert/strict");
const { cp, mkdtemp, readFile, rename, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { dirname, join } = require("node:path");
const { spawnSync } = require("node:child_process");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "standalone and batched checks mark resolved producer advisories stale",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const { analyzeProject, check, writeCheckBaseline } = require("../../index.js");
    const fixture = join(__dirname, "../../../../test-cases/check-baseline/producer-coverage");
    const root = await mkdtemp(join(tmpdir(), "check-baseline-"));
    try {
      await cp(fixture, root, { recursive: true });
      for (const [config, file, replacement, kind] of [
        ["queue.yml", "usage.ts", "usage.ts", "advisory:queues-check"],
        ["directive.yml", "src/directive.ts", "directive.ts", "advisory:unused-disable-directive"],
      ]) {
        const options = { root, config: join(root, config) };
        const initial = await writeCheckBaseline(options);
        assert.equal(initial.baselineRatchet.counts[kind].baselined, 1);
        await cp(join(root, "replacement", replacement), join(root, file));
        const standalone = await check(options);
        assert.equal(standalone.baselineRatchet.counts[kind].stale, 1);
        const batch = await analyzeProject({ ...options, reports: [{ type: "check" }] });
        assert.deepEqual(batch.reports[0].result.baselineRatchet, standalone.baselineRatchet);
      }
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  },
);

test(
  "JSON Lines refresh shares allowances with standalone and batched checks",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const { analyzeProject, check, writeCheckBaseline } = require("../../index.js");
    const fixture = join(__dirname, "../../../../test-cases/check-baseline/json-lines");
    const root = await mkdtemp(join(tmpdir(), "check-lines-"));
    try {
      await cp(fixture, root, { recursive: true });
      await writeCheckBaseline({ root });
      const contents = await readFile(join(root, ".sites.jsonl"), "utf8");
      const records = contents
        .trimEnd()
        .split("\n")
        .map((line) => JSON.parse(line));
      assert.deepEqual(records.shift(), { version: 2 });
      assert.deepEqual(
        records.map((entry) => entry.file),
        ["src/amber.ts", "src/birch.ts", "src/cedar.ts"],
      );
      const standalone = await check({ root });
      const batch = await analyzeProject({ root, reports: [{ type: "check" }] });
      assert.equal(
        standalone.baselineRatchet.counts["advisory:no-empty-or-comments-only-files"].baselined,
        3,
      );
      assert.deepEqual(batch.reports[0].result.baselineRatchet, standalone.baselineRatchet);
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  },
);

test(
  "filter-only MSBuild fallback preserves baseline writes, stale entries and new debt",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const { analyzeProject, check, writeCheckBaseline } = require("../../index.js");
    const { hasBlockingIncomplete } = require("./native-check-parity");
    const fixture = join(__dirname, "../../../../test-cases/check-baseline/filter-evaluation");
    const root = await mkdtemp(join(tmpdir(), "check-filter-baseline-"));
    try {
      await cp(fixture, root, { recursive: true });
      const options = { root, config: join(root, "filter-evaluation.yml") };
      const initial = await writeCheckBaseline(options);
      assert.equal(initial.baselineRatchet.baselineUpdated, true);
      assert.equal(initial.incomplete[0].consumer, "dotnet-test-filter");
      assert.equal(hasBlockingIncomplete(initial), false);

      const source = join(root, "src/chart.ts");
      const parked = join(root, "chart.saved");
      await rename(source, parked);
      const stale = await check(options);
      assert.equal(stale.baselineRatchet.stale.length, 1);
      const batch = await analyzeProject({
        ...options,
        reports: [{ type: "dependents", files: ["Static.csproj"] }, { type: "check" }],
      });
      assert.deepEqual(batch.reports[1].result.baselineRatchet, stale.baselineRatchet);
      await writeCheckBaseline(options);
      await rename(parked, source);
      const added = await check(options);
      assert.equal(added.baselineRatchet.new.length, 1);
      const blocking = { root, config: join(root, "blocking.yml") };
      assert.equal(hasBlockingIncomplete(await check(blocking)), true);
      await assert.rejects(writeCheckBaseline(blocking), /cannot write the check baseline/);
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  },
);

test(
  "batched traversals cannot change MSBuild check severity or baseline coverage",
  { skip: !addon?.endsWith(".node"), timeout: 120000 },
  async () => {
    const { analyzeProject, check, writeCheckBaseline } = require("../../index.js");
    const { hasBlockingIncomplete } = require("./native-check-parity");
    const fixture = join(__dirname, "../../../../test-cases/check-baseline/filter-evaluation");
    const root = await mkdtemp(join(tmpdir(), "check-batch-msbuild-"));
    try {
      await cp(fixture, root, { recursive: true });
      const filter = join(root, "filter-evaluation.yml");
      await writeCheckBaseline({ root, config: filter });
      const dependents = { type: "dependents", files: ["Static.csproj"] };
      const dependencies = { type: "dependencies", files: ["Static.csproj"] };
      const request = { type: "check" };
      for (const jobs of [1, 2]) {
        for (const [config, blocking] of [
          [filter, false],
          [join(root, "blocking.yml"), true],
          [join(root, "graph-import.yml"), false],
          [join(root, "graph-all.yml"), true],
        ]) {
          const options = { root, config, jobs };
          const standalone = await check(options);
          const cli =
            process.env.NO_MISTAKES_TEST_CLI_PATH ||
            join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
          const child = spawnSync(
            cli,
            [
              "check",
              "--root",
              root,
              "--config",
              config,
              "--jobs",
              String(jobs),
              "--format",
              "json",
              "--profile",
              "ci",
            ],
            { encoding: "utf8" },
          );
          assert.equal(child.status, blocking ? 1 : 0, child.stderr);
          assert.ok(standalone.baselineRatchet);
          assert.deepEqual(JSON.parse(child.stdout).incomplete, standalone.incomplete);
          assert.equal(
            standalone.incomplete[0].consumer,
            blocking ? "dotnet" : "dotnet-test-filter",
          );
          assert.equal(hasBlockingIncomplete(standalone), blocking);
          for (const reports of [
            [dependents, request],
            [request, dependents],
            [dependencies, request],
          ]) {
            const batch = await analyzeProject({ ...options, reports });
            const actual = batch.reports[reports.indexOf(request)].result;
            assert.deepEqual(actual.incomplete, standalone.incomplete);
            assert.equal(Number(hasBlockingIncomplete(actual)), child.status);
            assert.deepEqual(actual.baselineRatchet, standalone.baselineRatchet);
          }
        }
      }
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  },
);
