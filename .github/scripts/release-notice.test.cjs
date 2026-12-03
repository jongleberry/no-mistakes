const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { mkdtempSync, readFileSync, readdirSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const test = require("node:test");
const { stageReleaseNotice } = require("./release-notice.cjs");

const root = resolve(__dirname, "../..");
const notice = readFileSync(join(root, "crates/no-mistakes-tree-sitter-dockerfile/LICENSE"), "utf8");

test("release assets and every native npm tarball contain the vendored notice", () => {
  const temp = mkdtempSync(join(tmpdir(), "native-notice-"));
  try {
    stageReleaseNotice(temp);
    assert.equal(readFileSync(join(temp, "LICENSE-tree-sitter-dockerfile"), "utf8"), notice);

    const packages = readdirSync(join(root, "packages"))
      .filter((name) => /^no-mistakes-(darwin|linux|win32)-/.test(name));
    assert.equal(packages.length, 4);
    for (const name of packages) {
      const result = JSON.parse(execFileSync("npm", ["pack", join(root, "packages", name), "--json", "--pack-destination", temp], { encoding: "utf8" }));
      const license = execFileSync("tar", ["-xOf", join(temp, result[0].filename), "package/LICENSE"], { encoding: "utf8" });
      assert.ok(license.includes(notice.trimEnd()), `${name} is missing the vendored notice`);
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
});
