import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { test } from "node:test";
import { formatGreeting } from "./sample.mts";

test("greets directly and via subprocess", () => {
  assert.notEqual(process.env.FAIL_SAMPLE, "1", "forced fixture failure");
  assert.equal(formatGreeting("ci"), "hello ci");
  const child = spawnSync(process.execPath, [path.join(import.meta.dirname, "sample.mts"), "sub"], {
    encoding: "utf8",
  });
  assert.equal(child.status, 0);
  assert.equal(child.stdout.trim(), "hello sub");
});
