const { join } = require("node:path");
const { mkdtempSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { configureCompiledApiEnvironment } = require("./compiled-api-environment.js");
const { installNativeApiLockTrace } = require("./native-api-lock-trace.js");

configureCompiledApiEnvironment();

if (
  process.platform === "linux" &&
  process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node") &&
  process.env.NO_MISTAKES_VITEST_LIST !== "1"
) {
  // Forked test files need distinct native invocation locks; their own children inherit this one.
  const runtime = mkdtempSync(join(tmpdir(), "no-mistakes-api-runtime-"));
  process.env.XDG_RUNTIME_DIR = runtime;
  process.once("exit", () => rmSync(runtime, { recursive: true, force: true }));
}

if (
  process.env.NO_MISTAKES_NATIVE_API_LOCK_LOG &&
  process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node") &&
  process.env.NO_MISTAKES_VITEST_LIST !== "1"
) {
  installNativeApiLockTrace();
}

process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH ||= join(
  __dirname,
  "..",
  "..",
  "fixtures",
  "napi",
  "test-addon.js",
);

// With CI=true typescript-estree infers single-run mode and counts parses per file for the whole worker; tests share workers, so a repeat parse of one fixture loses module resolution.
process.env.TSESTREE_SINGLE_RUN ||= "false";
