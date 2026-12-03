const assert = require("node:assert/strict");
const { cp, mkdtemp, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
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
