const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { copyFileSync, mkdtempSync, readFileSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const { test } = require("node:test");
const { pathToFileURL } = require("node:url");

const repository = resolve(__dirname, "../../..");
const packageRoot = join(repository, "packages/no-mistakes");
const fixtureRoot = join(repository, "fixtures/napi/real-addon-dependencies");
const { nativeExportNames } = require(join(packageRoot, "scripts/api-tests/context.js"));

function buildLocalAddon() {
  const cargoArgs = [
    "build",
    "--locked",
    "-j",
    "2",
    "-p",
    "no-mistakes-napi",
    "--message-format=json-render-diagnostics",
  ];
  const options = {
    cwd: repository,
    encoding: "utf8",
    maxBuffer: 16 * 1024 * 1024,
    stdio: ["ignore", "pipe", "inherit"],
  };
  const output =
    process.platform === "win32"
      ? execFileSync("cargo", cargoArgs, options)
      : execFileSync("nice", ["-n", "10", "cargo", ...cargoArgs], options);

  let builtAddon;
  for (const line of output.split("\n")) {
    if (!line.startsWith("{")) continue;
    const message = JSON.parse(line);
    if (message.reason === "compiler-artifact" && message.target.name === "no_mistakes_napi") {
      builtAddon = message.filenames.find((file) => /\.(so|dylib|dll)$/.test(file));
    }
  }
  assert.ok(builtAddon, "Cargo must report the no-mistakes-napi cdylib artifact");
  return builtAddon;
}

async function verifyAddon(addonPath) {
  const previousAddonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
  process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH = addonPath;
  try {
    const native = require(addonPath);
    for (const exportName of nativeExportNames()) {
      assert.equal(typeof native[exportName], "function", `missing native export: ${exportName}`);
    }

    for (const key of Object.keys(require.cache)) {
      if (key.startsWith(packageRoot)) delete require.cache[key];
    }
    const cjsApi = require(join(packageRoot, "index.js"));
    const esmApi = await import(pathToFileURL(join(packageRoot, "index.mjs")).href);
    const expectedVersion = JSON.parse(
      readFileSync(join(packageRoot, "package.json"), "utf8"),
    ).version;
    assert.equal(await cjsApi.version(), expectedVersion);
    assert.equal(await esmApi.version(), expectedVersion);

    const expected = JSON.parse(readFileSync(join(fixtureRoot, "expected.json"), "utf8"));
    const actual = await cjsApi.dependencies({ root: fixtureRoot, files: ["entry.ts"] });
    assert.deepEqual(actual, expected);

    const txRoot = join(
      repository,
      "test-cases/rules/postgres-held-client-imported-calls/fixture/transaction-factories",
    );
    const txReport = await cjsApi.check({ root: txRoot });
    assert.ok(
      txReport.rules.some((finding) => finding.target === "external-call"),
      "async check() should report external-call for configured transactionFactories",
    );
    assert.ok(
      txReport.rules.some((finding) => finding.target === "held-pool-query"),
      "async check() should report held-pool-query for configured transactionFactories",
    );
    const txWithoutOption = await cjsApi.check({
      root: txRoot,
      config: join(txRoot, "without-option.yml"),
    });
    assert.deepEqual(txWithoutOption.rules, []);
  } finally {
    if (previousAddonPath === undefined) delete process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
    else process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH = previousAddonPath;
  }
}

if (process.argv.includes("--verify-addon")) {
  const configured = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
  assert.ok(configured, "expected NO_MISTAKES_TEST_NAPI_ADDON_PATH for child verification");
  verifyAddon(resolve(configured)).catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
} else {
  test("packages/no-mistakes loads the compiled N-API addon across CJS, ESM, and async JSON seams", async () => {
    const configured = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
    if (configured) {
      await verifyAddon(resolve(configured));
      return;
    }

    const builtAddon = buildLocalAddon();
    if (builtAddon.endsWith(".node")) {
      await verifyAddon(builtAddon);
      return;
    }

    // Run assertions in a child process so the addon DLL is unloaded before removing tempDir on Windows.
    const tempDir = mkdtempSync(join(tmpdir(), "nm-napi-contract-"));
    try {
      const nodeAddon = join(tempDir, "no-mistakes.node");
      copyFileSync(builtAddon, nodeAddon);
      execFileSync(process.execPath, [__filename, "--verify-addon"], {
        cwd: repository,
        stdio: "inherit",
        env: { ...process.env, NO_MISTAKES_TEST_NAPI_ADDON_PATH: nodeAddon },
      });
    } finally {
      rmSync(tempDir, { recursive: true, force: true });
    }
  });
}
