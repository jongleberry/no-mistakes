const { cp, mkdtemp, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const {
  assertParity,
  commandBase,
  dockerBase,
  envBase,
  gitize,
} = require("./github-actions-opt-in-policies-api.js");
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "compiled async check applies opt-in Actions env, command, and Docker policies",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const temp = await mkdtemp(join(tmpdir(), "no-mistakes-actions-opt-in-"));
    try {
      const envRoot = join(temp, "env");
      await cp(join(envBase, "fixture/unused"), envRoot, {
        recursive: true,
      });
      gitize(envRoot);
      await assertParity(
        envRoot,
        join(envBase, "configs/unused.yml"),
        "github-actions-env-policy",
        "no step, action input, or tracked script",
        106,
        ".github/workflows/readers.yml",
      );

      const commandRoot = join(commandBase, "fixture/require-env");
      await assertParity(
        commandRoot,
        join(commandBase, "configs/require-env.yml"),
        "github-actions-run-command-policy",
        "without required env",
        19,
        ".github/workflows/step-clean.yml",
      );

      const dockerRoot = join(dockerBase, "fixture/workspace-user");
      await assertParity(
        dockerRoot,
        join(dockerBase, "configs/workspace-user.yml"),
        "github-actions-docker-host-ports",
        "bind-mounts the workspace",
        37,
        ".github/workflows/clean.yml",
      );
    } finally {
      await rm(temp, { recursive: true, force: true });
    }
  },
);
