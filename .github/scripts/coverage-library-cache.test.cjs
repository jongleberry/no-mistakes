const { test } = require("node:test");
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const {
  appendFileSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} = require("node:fs");
const { tmpdir } = require("node:os");
const { dirname, join, resolve } = require("node:path");
const { cacheKey } = require("./coverage-library-cache.cjs");

const script = join(__dirname, "coverage-library-cache.cjs");
const fixture = resolve(__dirname, "../../fixtures/ci-coverage-cache/library");
const workspaceKey = "coverage-workspace-v3-Linux-X64-compiler-and-source";
const path = "debug/deps/no_mistakes-abcd";

function scenario(t) {
  const root = mkdtempSync(join(tmpdir(), "coverage-library-cache-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const target = join(root, "target");
  const executable = join(target, path);
  const manifest = join(root, "nm-coverage-cargo-inputs", "cargo-cache-inputs.json");
  const identity = join(root, "nm-coverage-library-executable", "identity.json");
  mkdirSync(dirname(executable), { recursive: true });
  mkdirSync(dirname(manifest));
  copyFileSync(join(fixture, "harness.fixture"), executable);
  const metadata = "target/nextest/binaries-metadata.json";
  mkdirSync(dirname(join(root, metadata)), { recursive: true });
  copyFileSync(join(fixture, "binaries-metadata.json"), join(root, metadata));
  const archive = join(root, "rust-tests.tar.zst");
  const pack = spawnSync("tar", ["--zstd", "--create", "--file", archive, metadata], {
    cwd: root,
    encoding: "utf8",
  });
  if (pack.error) throw pack.error;
  assert.equal(pack.status, 0, pack.stderr);
  copyFileSync(join(fixture, "cargo-cache-inputs.json"), manifest);
  const mtime = new Date("2026-01-01T01:00:00Z");
  utimesSync(executable, mtime, mtime);

  function invoke(mode, ...args) {
    const result = spawnSync(process.execPath, [script, mode, ...args], {
      cwd: root,
      encoding: "utf8",
    });
    if (result.error) throw result.error;
    return result;
  }

  const save = invoke("save", target, root, archive);
  assert.equal(save.status, 0, save.stderr);
  rmSync(executable);
  return { root, target, executable, manifest, identity, mtime, invoke };
}

test(
  "the coverage cache CLI pairs the archived harness with its compiler inputs",
  {
    skip: process.platform !== "linux",
  },
  (t) => {
    const { root, target, executable, manifest, identity, mtime, invoke } = scenario(t);
    const key = invoke("key", root, workspaceKey);
    assert.equal(key.status, 0, key.stderr);
    assert.match(
      key.stdout,
      /^coverage-lib-executable-v2-coverage-workspace-v3-Linux-X64-compiler-and-source-[0-9a-f]{64}\n$/,
    );
    appendFileSync(manifest, "\n");
    const different = invoke("key", root, workspaceKey);
    assert.equal(different.status, 0, different.stderr);
    assert.notEqual(different.stdout, key.stdout);
    assert.equal(different.stdout.trim(), cacheKey(root, workspaceKey));
    assert.equal(invoke("restore", target, root).status, 0);
    assert.equal(existsSync(executable), false);

    copyFileSync(join(fixture, "cargo-cache-inputs.json"), manifest);
    const paired = readFileSync(identity, "utf8");
    writeFileSync(identity, JSON.stringify({ ...JSON.parse(paired), path: "../no_mistakes-abcd" }));
    assert.match(invoke("restore", target, root).stderr, /Unexpected cached coverage/);
    writeFileSync(identity, paired);
    const restore = invoke("restore", target, root);
    assert.equal(restore.status, 0, restore.stderr);
    assert.deepEqual(readFileSync(executable), readFileSync(join(fixture, "harness.fixture")));
    assert.equal(statSync(executable).mtimeMs, mtime.getTime());
  },
);

test(
  "the coverage cache CLI rejects symlinked metadata before reading it",
  {
    skip: process.platform !== "linux",
  },
  (t) => {
    const { root, target, executable, manifest, identity, invoke } = scenario(t);
    const paired = readFileSync(identity, "utf8");
    rmSync(identity);
    symlinkSync(manifest, identity);
    assert.match(invoke("restore", target, root).stderr, /ELOOP/);
    rmSync(identity);
    writeFileSync(identity, paired);
    rmSync(manifest);
    symlinkSync(join(fixture, "cargo-cache-inputs.json"), manifest);
    assert.match(invoke("restore", target, root).stderr, /ELOOP/);
    assert.equal(existsSync(executable), false);
  },
);
