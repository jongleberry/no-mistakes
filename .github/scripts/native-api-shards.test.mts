// ci-tag: windows-native
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import os from "node:os";
import linuxInventory from "../../test-cases/native-api-shards/fixture/linux-inventory.json" with { type: "json" };
import { test } from "node:test";
import fs from "node:fs";
import path from "node:path";
import { partition, key } from "./native-api-shards.mts";
import { platformFiles, linuxFiles } from "./native-api-files.mts";
import inventory from "../../test-cases/native-api-shards/inventory.json" with { type: "json" };

test("native API shards collect the platform-specific addon suite while Linux retains all rule suites", () => {
  assert.deepEqual(platformFiles, ["packages/no-mistakes/scripts/real-napi-api.test.js"]);
  assert.ok(linuxFiles.includes("packages/no-mistakes/scripts/real-napi-api.test.js"));
  assert.ok(linuxFiles.includes("packages/no-mistakes/scripts/real-napi-rules-api.test.js"));
  assert.ok(
    linuxFiles.includes("packages/no-mistakes/scripts/dependabot-cooldown-policy-api.test.js"),
  );
  const source = fs.readFileSync(path.join(import.meta.dirname, "native-api-shards.mts"), "utf8");
  assert.match(source, /"list",\s*\.\.\.files,\s*"--no-static-parse"/);
  assert.match(source, /"run",\s*\.\.\.runFiles,\s*"--config"/);
  assert.match(source, /NO_MISTAKES_VITEST_LIST:\s*"1"/);
});

test("case shards partition all collected names exactly once with regex escaping", () => {
  for (const count of [1, 2, 3, 6]) {
    const plans = Array.from({ length: count }, (_, index) =>
      partition(inventory, index + 1, count),
    );
    for (const row of inventory) {
      for (const name of [row.name, key(row.name)])
        assert.equal(plans.filter((plan) => new RegExp(plan.pattern).test(name)).length, 1, name);
    }
    for (const plan of plans) assert.equal(plan.total, inventory.length);
    const matching = plans.find((plan) => new RegExp(plan.pattern).test("test 1"));
    assert.ok(matching);
    assert.ok(plans.every((plan) => !new RegExp(plan.pattern).test("test 100")));
  }
});

test("API case partition rejects empty and invalid inventories", () => {
  assert.throws(() => partition([], 1, 1), /inventory/);
  assert.throws(() => partition(inventory, 0, 1), /shard/);
  assert.throws(() => partition(inventory, 2, 1), /shard/);
  assert.throws(() => partition(inventory, 1, 0), /shard/);
});

test("native API runner collects dynamic cases and executes case filters without rebuilding", () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-shards-"));
  fs.cpSync(path.resolve(import.meta.dirname, "../../test-cases/native-api-shards/fixture"), directory, {
    recursive: true,
  });
  const script = path.join(import.meta.dirname, "native-api-shards.mts");
  const invoke = (index, env = {}) =>
    spawnSync(process.execPath, ["driver.cjs", script, String(index), "3"], {
      cwd: directory,
      encoding: "utf8",
      env: { ...process.env, ...env },
    });
  try {
    const executed = [];
    for (let index = 1; index <= 3; index++) {
      const result = invoke(index);
      assert.equal(result.status, 0, result.stderr);
      executed.push(
        ...JSON.parse(
          fs.readFileSync(path.join(directory, "target/native-api-tests.json"), "utf8"),
        ),
      );
    }
    const sorted = (rows) => rows.map((row) => `${row.file}:${row.name}`).sort();
    assert.deepEqual(sorted(executed), sorted(inventory));
    const widePattern = Array.from({ length: 400 }, (_, index) => ({
      file: inventory[0].file,
      name: `synthetic case ${index} ${"long title ".repeat(20)}`,
    }));
    const widePlan = partition(widePattern, 1, 2);
    assert.ok(widePlan.pattern.length > 32767);
    assert.ok(new RegExp(widePlan.pattern).test(widePattern[0].name));
    const commands = fs
      .readFileSync(path.join(directory, "commands.jsonl"), "utf8")
      .trim()
      .split("\n")
      .map(JSON.parse);
    assert.equal(commands.length, 6);
    for (const args of commands) {
      assert.deepEqual(args.slice(1, 1 + platformFiles.length), platformFiles);
      assert.ok(args.includes("--coverage=false"));
      assert.ok(!args.includes("--pool=threads"));
      assert.ok(!args.some((arg) => arg.includes("cargo")));
    }
    fs.writeFileSync(path.join(directory, "commands.jsonl"), "");
    const profiled = invoke(1, { LLVM_PROFILE_FILE: "/tmp/napi-%9m.profraw" });
    assert.equal(profiled.status, 0, profiled.stderr);
    const profiledCommands = fs
      .readFileSync(path.join(directory, "commands.jsonl"), "utf8")
      .trim()
      .split("\n")
      .map(JSON.parse);
    assert.ok(profiledCommands[1].includes("--pool=threads"));
    const failed = invoke(1, { NATIVE_API_FIXTURE_EXIT: "17" });
    assert.equal(failed.status, 17, failed.stderr);
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});

test("Linux runner shards execute the complete expanded inventory once and reject unknown scopes", () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-linux-shards-"));
  fs.cpSync(path.resolve(import.meta.dirname, "../../test-cases/native-api-shards/fixture"), directory, {
    recursive: true,
  });
  const script = path.join(import.meta.dirname, "native-api-shards.mts");
  const expected = linuxInventory;
  const invoke = (index, suite) =>
    spawnSync(process.execPath, ["driver.cjs", script, String(index), "4", suite], {
      cwd: directory,
      encoding: "utf8",
      env: {
        ...process.env,
        LLVM_PROFILE_FILE: "/tmp/ignored-%9m.profraw",
        NATIVE_API_FIXTURE_SUITE: "linux",
      },
    });
  try {
    assert.equal(new Set(linuxFiles).size, linuxFiles.length);
    assert.deepEqual([...new Set(expected.map((row) => row.file))].sort(), [...linuxFiles].sort());
    assert.ok(platformFiles.every((file) => linuxFiles.includes(file)));
    const executed = [];
    for (let index = 1; index <= 4; index++) {
      const result = invoke(index, "linux");
      assert.equal(result.status, 0, result.stderr);
      executed.push(
        ...JSON.parse(
          fs.readFileSync(path.join(directory, "target/native-api-tests.json"), "utf8"),
        ),
      );
    }
    const sorted = (rows) => rows.map((row) => `${row.file}:${row.name}`).sort();
    assert.deepEqual(sorted(executed), sorted(expected));
    const commands = fs
      .readFileSync(path.join(directory, "commands.jsonl"), "utf8")
      .trim()
      .split("\n")
      .map(JSON.parse);
    assert.equal(commands.length, 8);
    const runFileUnion = new Set();
    for (let offset = 0; offset < commands.length; offset += 2) {
      const listArgs = commands[offset];
      const runArgs = commands[offset + 1];
      assert.deepEqual(listArgs.slice(1, 1 + linuxFiles.length), linuxFiles);
      const patternIndex = runArgs.indexOf("--config");
      const shardRunFiles = runArgs.slice(1, patternIndex);
      const expectedFiles = linuxFiles.filter((file) =>
        partition(expected, offset / 2 + 1, 4).files.includes(file),
      );
      assert.deepEqual(shardRunFiles, expectedFiles);
      assert.ok(!runArgs.includes("--pool=threads"));
      assert.ok(shardRunFiles.length < linuxFiles.length);
      for (const file of shardRunFiles) runFileUnion.add(file);
    }
    assert.deepEqual([...runFileUnion].sort(), [...linuxFiles].sort());
    const invalid = invoke(1, "unknown");
    assert.equal(invalid.status, 1);
    assert.match(invalid.stderr, /suite must be platform or linux/);
    const invalidCli = spawnSync(process.execPath, [script, "1", "4", "unknown"], {
      cwd: directory,
      encoding: "utf8",
    });
    assert.equal(invalidCli.status, 1);
    assert.match(invalidCli.stderr, /suite must be linux/);
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
