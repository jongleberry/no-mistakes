const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const path = require("node:path");
const { test } = require("node:test");
const { formatGreeting } = require("./sample.cjs");

test("greets directly and via subprocess", () => {
  assert.notEqual(process.env.FAIL_SAMPLE, "1", "forced fixture failure");
  assert.equal(formatGreeting("ci"), "hello ci");
  const child = spawnSync(process.execPath, [path.join(__dirname, "sample.cjs"), "sub"], {
    encoding: "utf8",
  });
  assert.equal(child.status, 0);
  assert.equal(child.stdout.trim(), "hello sub");
});
