const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "every spelling of a root and of a file gives the same result",
  { skip: !addon?.endsWith(".node") },
  () => {
    const child = spawnSync(process.execPath, [join(__dirname, "path-spellings-child.js")], {
      cwd: join(__dirname, "../../../../test-cases/node-api/path-spellings/fixture"),
      encoding: "utf8",
      timeout: 60_000,
    });
    assert.equal(child.status, 0, child.stderr);
    assert.deepEqual(JSON.parse(child.stdout).problems, []);
  },
);
