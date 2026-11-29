const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { copyFileSync, mkdtempSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const { test } = require("node:test");

const repository = resolve(__dirname, "../../..");
const fixture = join(repository, "test-cases/keyed-diff/npm/fixture");

function nativeArtifacts() {
  const cli = process.env.NO_MISTAKES_TEST_CLI_PATH;
  const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
  if (cli || addon) {
    assert.ok(cli && addon, "provide paths to both native artifacts");
    return { cli: resolve(cli), addon: resolve(addon) };
  }

  const cargoArgs = [
    "build",
    "--locked",
    "-j",
    "2",
    "-p",
    "no-mistakes",
    "-p",
    "no-mistakes-napi",
    "--message-format=json-render-diagnostics",
  ];
  const options = { cwd: repository, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] };
  const output =
    process.platform === "win32"
      ? execFileSync("cargo", cargoArgs, options)
      : execFileSync("nice", ["-n", "10", "cargo", ...cargoArgs], options);
  let builtCli;
  let builtAddon;
  for (const line of output.split("\n")) {
    if (!line.startsWith("{")) continue;
    const message = JSON.parse(line);
    if (message.reason !== "compiler-artifact") continue;
    if (message.target.name === "no-mistakes" && message.executable) {
      builtCli = message.executable;
    }
    if (message.target.name === "no_mistakes_napi") {
      builtAddon = message.filenames.find((file) => /\.(so|dylib|dll)$/.test(file));
    }
  }
  assert.ok(builtCli && builtAddon, "Cargo must report the CLI and addon build artifacts");
  return { cli: builtCli, addon: builtAddon };
}

function isolateGitEnvironment(context) {
  // N-API starts Git in this process, so the fixture needs the same environment as the CLI.
  const names = execFileSync("git", ["rev-parse", "--local-env-vars"], { encoding: "utf8" });
  for (const name of names.trim().split(/\r?\n/)) {
    const value = process.env[name];
    if (value === undefined) continue;
    delete process.env[name];
    context.after(() => {
      process.env[name] = value;
    });
  }
}

test("the CLI and Node addon expose the lockfile crate's npm diff", async (context) => {
  isolateGitEnvironment(context);
  const { cli, addon } = nativeArtifacts();
  const root = mkdtempSync(join(tmpdir(), "nm-lockfile-contract-"));
  context.after(() => rmSync(root, { recursive: true, force: true }));

  const lockfile = "package-lock.json";
  copyFileSync(join(fixture, "base.json"), join(root, lockfile));
  const git = (args) => execFileSync("git", args, { cwd: root, encoding: "utf8" });
  git(["init", "--quiet"]);
  git(["add", "--", lockfile]);
  git([
    "-c",
    "user.name=Lockfile Test",
    "-c",
    "user.email=test@example.com",
    "-c",
    "commit.gpgSign=false",
    "-c",
    "core.hooksPath=.",
    "commit",
    "--quiet",
    "-m",
    "Base lockfile",
  ]);
  copyFileSync(join(fixture, "head.json"), join(root, lockfile));

  const nativeModule = { exports: {} };
  process.dlopen(nativeModule, addon);
  const cliOutput = execFileSync(
    cli,
    ["lockfile", "diff", "--root", root, "--base", "HEAD", "--lockfile", lockfile],
    { encoding: "utf8" },
  );
  const options = Buffer.from(JSON.stringify({ root, base: "HEAD", lockfile }));
  const napiOutput = await nativeModule.exports.lockfileDiffJson(options);

  const expected = [
    { lockfile, manager: "npm", added: ["added"], removed: ["removed"], changed: ["alpha"] },
  ];
  assert.deepEqual(JSON.parse(cliOutput), expected);
  assert.deepEqual(JSON.parse(napiOutput), expected);
});
