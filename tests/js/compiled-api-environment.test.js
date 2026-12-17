const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const { configureCompiledApiEnvironment } = require("./compiled-api-environment.js");

for (const platform of ["darwin", "win32"]) {
  test(`compiled ${platform} setup selects the existing process-isolated invocation lock`, () => {
    const env = { NO_MISTAKES_TEST_NAPI_ADDON_PATH: "/compiled/addon.node" };
    configureCompiledApiEnvironment({ platform, env });
    assert.equal(
      env["CARGO_BIN_EXE_no-mistakes"],
      join("/compiled", platform === "win32" ? "no-mistakes.exe" : "no-mistakes"),
    );
    assert.equal(env.XDG_RUNTIME_DIR, undefined);

    const overridden = { ...env, NO_MISTAKES_TEST_CLI_PATH: "/explicit/cli" };
    configureCompiledApiEnvironment({ platform, env: overridden });
    assert.equal(overridden["CARGO_BIN_EXE_no-mistakes"], "/explicit/cli");
  });
}

test("mock addons and Linux setup preserve the incoming environment", () => {
  for (const platform of ["linux", "darwin", "win32"]) {
    for (const addon of [undefined, "/mock/addon.js", "/compiled/addon.node"]) {
      if (platform !== "linux" && addon?.endsWith(".node")) continue;
      const env = { NO_MISTAKES_TEST_NAPI_ADDON_PATH: addon, XDG_RUNTIME_DIR: "/runtime" };
      const before = { ...env };
      configureCompiledApiEnvironment({ platform, env });
      assert.deepEqual(env, before);
    }
  }
});
