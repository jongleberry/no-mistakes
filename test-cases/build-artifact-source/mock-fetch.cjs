const assert = require("node:assert/strict");
const saved = require("./scenarios.json");

const endpoint = `https://api.github.com/repos/${saved.environment.GITHUB_REPOSITORY}/actions/runs/${saved.environment.REUSE_BUILD_RUN_ID}`;
globalThis.fetch = async (url) => {
  assert.ok(url === endpoint || url === `${endpoint}/artifacts?per_page=100`);
  return {
    ok: true,
    json: async () =>
      url === endpoint ? { ...saved.run, ...saved.coldRun } : saved.artifactInventory,
  };
};
