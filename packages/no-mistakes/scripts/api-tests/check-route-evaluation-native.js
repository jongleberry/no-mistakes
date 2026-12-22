const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { rename, unlink } = require("node:fs/promises");
const { join } = require("node:path");
const { assertNativeCheckParity } = require("./native-check-parity");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

const hasSdk = addon?.endsWith(".node") && spawnSync("dotnet", ["--version"]).status === 0;

for (const staticProjects of [true, false]) {
  const reason = staticProjects ? "missing SDK" : "failed import";
  for (const [configName, blocking] of [
    ["typescript", false],
    ["excluded", false],
    ["filtered", false],
    ["multiple", true],
    ["blocking", true],
  ]) {
    test(
      `route scope ${configName} preserves check and baseline outcomes with ${reason}`,
      { skip: !addon?.endsWith(".node") || (!staticProjects && !hasSdk) },
      async () => {
        const { writeCheckBaseline } = require("../../index.js");
        await assertNativeCheckParity({
          addon,
          staticProjects,
          fixtureRelativeDir: "../../../../test-cases/check-baseline/filter-evaluation",
          configName,
          tempPrefix: "route-evaluation-",
          prepare: (root) => rename(join(root, "empty.jsonl"), join(root, ".sites.jsonl")),
          async verify(report, root, cli) {
            assert.equal(report.incomplete.length, 1);
            const [failure] = report.incomplete;
            assert.equal(failure.consumer, blocking ? "dotnet" : "dotnet-test-filter");
            assert.match(
              failure.message,
              staticProjects ? /executable unavailable/ : /Missing\.props/,
            );
            const config = join(root, `${configName}.yml`);
            const baseline = join(root, ".sites.jsonl");
            await unlink(baseline);
            const write = writeCheckBaseline({ root, config });
            if (blocking) {
              await assert.rejects(write, /cannot write the check baseline/);
            } else {
              assert.equal((await write).baselineRatchet.baselineUpdated, true);
              await unlink(baseline);
            }
            const child = spawnSync(
              cli,
              ["check", "--root", root, "--config", config, "--write-baseline", "--format", "json"],
              { encoding: "utf8" },
            );
            assert.equal(child.status, blocking ? 2 : 0, child.stderr);
            if (blocking) assert.match(child.stderr, /cannot write the check baseline/);
            else assert.equal(JSON.parse(child.stdout).baselineRatchet.baselineUpdated, true);
            return blocking;
          },
        });
      },
    );
  }
}
