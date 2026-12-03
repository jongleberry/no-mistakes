const { test } = require("node:test");
const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const {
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
const { dirname, join } = require("node:path");
const { restore } = require("./coverage-library-cache.cjs");

test("only restores the library executable paired with the cached compiler inputs", (t) => {
  const root = mkdtempSync(join(tmpdir(), "coverage-library-cache-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const target = join(root, "target");
  const cache = join(root, "nm-coverage-library-executable");
  const manifest = join(root, "nm-coverage-cargo-inputs", "cargo-cache-inputs.json");
  const path = "debug/build/no-mistakes/abcd/out/no_mistakes-abcd";
  const executable = join(cache, "executable");
  const identity = join(cache, "identity.json");
  mkdirSync(dirname(join(target, path)), { recursive: true });
  mkdirSync(cache);
  mkdirSync(dirname(manifest));
  writeFileSync(executable, "instrumented");
  const mtime = new Date("2026-01-01T01:00:00Z");
  utimesSync(executable, mtime, mtime);
  writeFileSync(manifest, "workspace inputs");
  const inputs = createHash("sha256").update("workspace inputs").digest("hex");
  writeFileSync(identity, JSON.stringify({ path, inputs: "0".repeat(64) }));
  restore(target, root);
  assert.equal(existsSync(join(target, path)), false);
  writeFileSync(identity, JSON.stringify({ path: "../no_mistakes-abcd", inputs }));
  assert.throws(() => restore(target, root), /Unexpected cached/);
  writeFileSync(identity, JSON.stringify({ path, inputs }));
  restore(target, root);
  assert.equal(readFileSync(join(target, path), "utf8"), "instrumented");
  assert.equal(statSync(join(target, path)).mtimeMs, mtime.getTime());

  rmSync(identity);
  symlinkSync(manifest, identity);
  assert.throws(() => restore(target, root), /ELOOP/);
  rmSync(identity);
  writeFileSync(identity, JSON.stringify({ path, inputs }));
  rmSync(manifest);
  symlinkSync(executable, manifest);
  assert.throws(() => restore(target, root), /ELOOP/);
});
