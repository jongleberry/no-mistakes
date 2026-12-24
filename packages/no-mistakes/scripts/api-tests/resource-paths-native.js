const assert = require("node:assert/strict");
const { cp, mkdtemp, rename, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const { gitize } = require("../github-actions-opt-in-policies-api.js");

const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const fixture = join(
  __dirname,
  "../../../../fixtures/gitignore/forbidden-dependencies-untracked-resource",
);

async function assertRouteIsRead(root, state) {
  const api = require("../../index.js");
  const options = { files: ["src/api.ts"], relationships: ["resource"] };
  const direct = await api.dependencies({ root, ...options });
  const batch = await api.analyzeProject({
    root,
    reports: [{ type: "dependencies", ...options }, { type: "check" }],
  });
  assert.deepEqual(
    direct.files.map((file) => file.path.replaceAll("\\", "/")),
    ["data/route.json"],
    state,
  );
  assert.deepEqual(batch.reports[0].result, direct, state);
  assert.equal(batch.reports[1].result.rules.length, 1, state);
  assert.deepEqual(batch.reports[1].result, await api.check({ root }), state);
}

// Git prints `/` on Windows too, so a file in a subfolder is the case that
// loses its edge when the inventory keeps Git's spelling.
test(
  "compiled resource edges reach tracked and untracked files in a subfolder",
  { skip: !addon?.endsWith(".node"), timeout: 20_000 },
  async () => {
    const temp = await mkdtemp(join(tmpdir(), "no-mistakes-resource-paths-"));
    const root = join(temp, "project");
    try {
      await cp(fixture, root, { recursive: true });
      await rename(join(root, ".gitignore.fixture"), join(root, ".gitignore"));
      gitize(root);
      await assertRouteIsRead(root, "tracked");

      await rm(join(root, ".git", "index"));
      await assertRouteIsRead(root, "untracked");
    } finally {
      await rm(temp, { recursive: true, force: true });
    }
  },
);
