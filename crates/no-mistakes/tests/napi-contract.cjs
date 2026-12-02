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

function resolveAddon(context) {
  const configured = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
  if (configured) return resolve(configured);

  const cargoArgs = [
    "build",
    "--locked",
    "-j",
    "2",
    "-p",
    "no-mistakes-napi",
    "--message-format=json-render-diagnostics",
  ];
  const options = { cwd: repository, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] };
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
  if (builtAddon.endsWith(".node")) return builtAddon;

  const tempDir = mkdtempSync(join(tmpdir(), "nm-napi-contract-"));
  context.after(() => rmSync(tempDir, { recursive: true, force: true }));
  const nodeAddon = join(tempDir, "no-mistakes.node");
  copyFileSync(builtAddon, nodeAddon);
  return nodeAddon;
}

test("packages/no-mistakes loads the compiled N-API addon across CJS, ESM, and async JSON seams", async (context) => {
  const addonPath = resolveAddon(context);
  const previousAddonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
  process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH = addonPath;
  context.after(() => {
    if (previousAddonPath === undefined) delete process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
    else process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH = previousAddonPath;
  });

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
});
