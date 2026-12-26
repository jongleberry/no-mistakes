const assert = require("node:assert/strict");
const { existsSync, mkdtempSync, rmSync, writeFileSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;

const { stageNative } = require("./stage-native");

test("stages only no-mistakes.node when no standalone CLI binary is provided", async () => {
  const root = mkdtempSync(join(tmpdir(), "stage-native-"));
  try {
    const addon = join(root, "input.node");
    writeFileSync(addon, "addon-bytes");
    const result = await stageNative({
      packageName: "no-mistakes-darwin-arm64",
      addon,
      platform: "darwin",
      root,
    });
    assert.equal(result.cli, undefined);
    assert.equal(existsSync(result.addon), true);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("stages both addon and CLI binary when binary is provided", async () => {
  const root = mkdtempSync(join(tmpdir(), "stage-native-"));
  try {
    const addon = join(root, "input.node");
    const binary = join(root, "no-mistakes");
    writeFileSync(addon, "addon-bytes");
    writeFileSync(binary, "cli-bytes");
    const unixResult = await stageNative({
      packageName: "no-mistakes-linux-x64-gnu",
      addon,
      binary,
      platform: "linux",
      root,
    });
    assert.match(unixResult.cli, /no-mistakes$/);
    assert.equal(existsSync(unixResult.cli), true);
    assert.equal(existsSync(unixResult.addon), true);

    const winResult = await stageNative({
      packageName: "no-mistakes-win32-x64-msvc",
      addon,
      binary,
      platform: "win32",
      root,
    });
    assert.match(winResult.cli, /no-mistakes\.exe$/);
    assert.equal(existsSync(winResult.cli), true);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
