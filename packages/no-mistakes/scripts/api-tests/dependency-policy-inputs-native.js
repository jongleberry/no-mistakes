const { spawnSync } = require("node:child_process");
const { dirname, join } = require("node:path");
const { assert, test, repositoryRoot } = require("./context");

const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const rulesRoot = join(repositoryRoot, "test-cases/rules");

const CASES = [
  ["package-json-registry-only", "fixture/npm-pass", "configs/npm-lockfile.yml", 0],
  ["package-json-registry-only", "fixture/npm-fail", "configs/npm-lockfile.yml", 1],
  ["package-json-registry-only", "fixture/yarn-berry-fail", "configs/yarn-lockfile.yml", 1],
  ["package-json-registry-only", "fixture/bun-fail", "configs/bun-lockfile.yml", 1],
  ["package-json-registry-only", "fixture/bun-lockb", "configs/bun-lockb.yml", 1],
  ["package-json-no-exact-versions", "fixture/pass", "configs/empty.yml", 0],
  ["package-json-no-exact-versions", "fixture/fail", "configs/empty.yml", 1],
  ["forbidden-workspace-closure", "npm-clean", "configs/npm-lock.yml", 0],
  ["forbidden-workspace-closure", "npm-transitive-fail", "configs/npm-lock.yml", 1],
  ["forbidden-workspace-closure", "yarn-berry-transitive-fail", "configs/yarn-lock.yml", 1],
  ["forbidden-workspace-closure", "bun-transitive-fail", "configs/bun-lock.yml", 1],
  ["forbidden-workspace-closure", "bun-lockb-binary", "configs/bun-lockb.yml", 1],
  ["dependency-license-policy", "fixture/npm-query-pass", "configs/npm-query.yml", 0],
  ["dependency-license-policy", "fixture/npm-query-fail", "configs/npm-query.yml", 1],
  ["dependency-license-policy", "fixture/yarn-table-fail", "configs/yarn-table.yml", 1],
  ["dependency-license-policy", "fixture/cyclonedx-fail", "configs/cyclonedx.yml", 1],
  [
    "dependency-license-policy",
    "fixture/cyclonedx-lockfile-advise",
    "configs/cyclonedx-advise.yml",
    0,
  ],
];

for (const [rule, fixture, configFile, expectedStatus] of CASES) {
  test(
    `npm/yarn/bun ${rule} (${fixture}) agrees across CLI and async Node`,
    { skip: !addon?.endsWith(".node"), timeout: 20_000 },
    async () => {
      const api = require("../../index.js");
      const esm = await import("../../index.mjs");
      const options = {
        root: join(rulesRoot, rule, fixture),
        config: join(rulesRoot, rule, configFile),
      };
      const cli =
        process.env.NO_MISTAKES_TEST_CLI_PATH ||
        join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
      const child = spawnSync(
        cli,
        [
          "check",
          "--lock-timeout",
          "0",
          "--root",
          options.root,
          "--config",
          options.config,
          "--format",
          "json",
        ],
        { encoding: "utf8" },
      );
      assert.equal(child.error, undefined);
      assert.equal(child.status, expectedStatus, child.stderr);
      const expected = JSON.parse(child.stdout);

      const cjsReport = await api.check(options);
      assert.deepEqual(cjsReport, expected);
      assert.deepEqual(await esm.check(options), expected);
      const batch = await api.analyzeProject({ ...options, reports: [{ type: "check" }] });
      assert.deepEqual(batch.reports[0].result, expected);
    },
  );
}
