import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { discardLinuxCache } from "./linux-cache-discard.mts";
import { readWorkflow } from "./workflow-contract.mts";

const root = join(import.meta.dirname, "../..");
const fixture = join(root, "fixtures/ci-native-cache/discard");

test("rejects unknown layouts before attempting removal", async () => {
  await assert.rejects(discardLinuxCache("other"), /Expected linux or consumer-check/);
});

for (const [file, job, prefix, profile] of [
  ["ci", "linux-runtime", "linux", "debug"],
  ["consumer-check", "build", "consumer-check", "consumer-check"],
]) {
  const { steps } = readWorkflow(join(root, ".github/workflows", file + ".yml")).jobs[job];
  const id = prefix + "-workspace-cache";
  const index = steps.findIndex((step) => step.id === id);
  const restore = steps[index];
  const cleanup = steps[index + 1];
  const timestamps = steps[index + 2];

  test(prefix + " builds cold after a timeout or missing matched key", () => {
    assert.equal(restore["continue-on-error"], true);
    assert.equal(restore["timeout-minutes"], 3);
    assert.equal(
      cleanup.if.replace(/\s+/g, " "),
      `\${{ !cancelled() && steps.${id}.outcome != 'skipped' && (steps.${id}.outcome != 'success' || !steps.${id}.outputs.cache-matched-key) }}`,
    );
    assert.equal(cleanup["timeout-minutes"], 2);
    assert.ok(!cleanup["continue-on-error"]);
    assert.match(timestamps.name, /Restore verified .* compiler input timestamps/);
    assert.ok(timestamps.if.includes(`steps.${id}.outcome == 'success'`));
    assert.ok(timestamps.if.includes(`steps.${id}.outputs.cache-matched-key`));
    const builds = steps.filter((step) => step.run?.includes("cargo build"));
    assert.equal(builds.length, prefix === "linux" ? 2 : 1);
    for (const build of builds) {
      assert.ok(steps.indexOf(build) > index + 2);
      assert.ok(!build.if?.includes(id));
      assert.ok(!build["continue-on-error"]);
    }
    const capture = steps.find((step) => step.run?.includes("cargo-cache-inputs.mts capture"));
    const save = steps.find((step) => step.uses?.startsWith("actions/cache/save@"));
    for (const step of [capture, save]) {
      assert.ok(step.if.includes(`steps.${id}.outcome == 'success'`));
      assert.ok(step.if.includes(`steps.${id}.outputs.cache-primary-key`));
      assert.ok(step.if.includes(`steps.${id}.outputs.cache-hit != 'true'`));
      assert.ok(step.if.includes("github.ref == 'refs/heads/main'"));
    }
    assert.equal(save.with.path, restore.with.path);
  });

  if (prefix === "consumer-check") {
    test("historical refs without extractor cleanup skip the workspace restore", () => {
      assert.equal(restore.if, "${{ hashFiles('.github/scripts/linux-cache-discard.mts') != '' }}");
    });
  }

  test(
    prefix + " discards partial workspace artifacts",
    { skip: process.platform === "win32" },
    (t) => {
      const scratch = mkdtempSync(join(tmpdir(), "linux-cache-"));
      t.after(() => rmSync(scratch, { recursive: true, force: true }));
      const workspace = join(scratch, "workspace");
      const runnerTemp = join(scratch, "runner temp");
      const target = join(workspace, "target");
      const inputs = join(runnerTemp, prefix + "-cargo-inputs");
      mkdirSync(join(workspace, ".github"), { recursive: true });
      symlinkSync(import.meta.dirname, join(workspace, ".github/scripts"), "dir");
      cpSync(join(fixture, "workspace/target/debug"), join(target, profile), { recursive: true });
      cpSync(join(fixture, "workspace/target/.rustc_info.json"), join(target, ".rustc_info.json"));
      cpSync(join(fixture, "runner-temp/nm-cargo-inputs"), inputs, { recursive: true });
      cpSync(join(fixture, "workspace/target/debug"), join(target, "keep"), { recursive: true });
      assert.deepEqual(restore.with.path.trim().split("\n"), [
        "target/" + profile,
        "target/.rustc_info.json",
        "${{ runner.temp }}/" + prefix + "-cargo-inputs",
      ]);
      const result = spawnSync("bash", ["-euc", cleanup.run], {
        cwd: workspace,
        env: { ...process.env, GITHUB_WORKSPACE: workspace, RUNNER_TEMP: runnerTemp },
        encoding: "utf8",
      });
      assert.equal(result.status, 0, result.stderr);
      for (const p of [join(target, profile), join(target, ".rustc_info.json"), inputs]) {
        assert.ok(!existsSync(p), p);
      }
      assert.ok(existsSync(join(target, "keep")));
    },
  );
}
