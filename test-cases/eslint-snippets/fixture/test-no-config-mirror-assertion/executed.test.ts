import { execFile, execFileSync, exec, execSync, fork, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join, normalize, resolve } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";

const repoRoot = resolve(import.meta.dirname, "..");

it("allows reading a script that the test executes via spawnSync", () => {
  const scriptPath = join(repoRoot, "scripts/check.sh");
  const text = readFileSync(scriptPath, "utf8");
  const result = spawnSync("bash", [scriptPath], { encoding: "utf8" });
  expect(result.status).toBe(0);
  expect(text).toContain("set -euo pipefail");
});

it("allows reading a script executed directly via execFile", () => {
  const scriptPath = join(repoRoot, "scripts/run.sh");
  const text = readFileSync(scriptPath, "utf8");
  execFile(scriptPath, ["--dry-run"], () => {});
  expect(text).toContain("#!/usr/bin/env bash");
});

it("allows equivalent static paths between readFileSync and execFileSync", () => {
  const text = readFileSync(join(repoRoot, "scripts/lint.mjs"), "utf8");
  execFileSync(process.execPath, [join(repoRoot, "scripts/lint.mjs")]);
  expect(text).toContain("process.exitCode");
});

describe("suite with beforeAll execution", () => {
  const scriptPath = join(repoRoot, "scripts/release.sh");
  beforeAll(() => {
    spawnSync("bash", ["-n", scriptPath]);
  });

  it("allows reading script executed in beforeAll", () => {
    const text = readFileSync(scriptPath, "utf8");
    expect(text).toContain("set -e");
  });
});

it("executes the script named by a static shell command", () => {
  exec("node script.js", () => {});
  expect(readFileSync("script.js", "utf8")).toContain("process.exitCode");
});

it("executes a quoted script path", () => {
  const cmd = 'node "scripts/check service.js"';
  execSync(cmd);
  expect(readFileSync("scripts/check service.js", "utf8")).toContain("process.exitCode");
});

it("does not exempt a script mentioned by a compound shell command", () => {
  execSync("true || node script.js");
  expect(readFileSync("script.js", "utf8")).toContain("process.exitCode");
});

it("does not exempt a path printed by another program", () => {
  execSync("echo script.js");
  expect(readFileSync("script.js", "utf8")).toContain("process.exitCode");
});

it("resolves a static script against the child working directory", () => {
  execSync("node script.js", { cwd: "scripts" });
  expect(readFileSync("scripts/script.js", "utf8")).toContain("process.exitCode");
  expect(readFileSync("script.js", "utf8")).toContain("process.exitCode");
});

declare const childWorkingDirectory: string;
it("preserves the finding when the child working directory is unknown", () => {
  execSync("node script.js", { cwd: childWorkingDirectory });
  expect(readFileSync("script.js", "utf8")).toContain("process.exitCode");
});

declare const childOptions: object;
it("preserves the finding when options may supply a child working directory", () => {
  execSync("node script.js", { ...childOptions });
  expect(readFileSync("script.js", "utf8")).toContain("process.exitCode");
});

it("allows a literal tilde inside the executable path", () => {
  execSync("./scripts/check~legacy.sh");
  expect(readFileSync("./scripts/check~legacy.sh", "utf8")).toContain("exit 0");
});

it("does not assume a PATH command lives in the test cwd", () => {
  execSync("node script.js");
  expect(readFileSync("node", "utf8")).toContain("exit 0");
});

it("does not trust the old cwd of mutated exec options", () => {
  const options = { cwd: "scripts" };
  options.cwd = "other";
  execSync("node script.js", options);
  expect(readFileSync("scripts/script.js", "utf8")).toContain("process.exitCode");
});

it("uses the cwd of options that only reach one command", () => {
  const options = { cwd: "scripts" };
  execSync("node script.js", options);
  expect(readFileSync("scripts/script.js", "utf8")).toContain("process.exitCode");
});

it("keeps an absolute composed path independent of the child cwd", () => {
  const manifest = join("/synthetic-repo", "scripts/manifest.json");
  const scriptPath = normalize(join(dirname(manifest), "script.js"));
  execSync(`node "${scriptPath}"`, { cwd: "other" });
  expect(readFileSync("/synthetic-repo/scripts/script.js", "utf8")).toContain("process.exitCode");
});

it("resolves argv paths against the child working directory", () => {
  execFileSync("node", ["script.js"], { cwd: "scripts" });
  expect(readFileSync("scripts/script.js", "utf8")).toContain("exit 0");
  expect(readFileSync("script.js", "utf8")).toContain("exit 0");
});

it("preserves the finding for relative argv paths when the child cwd is unknown", () => {
  spawnSync("node", ["script.js"], { cwd: childWorkingDirectory });
  expect(readFileSync("script.js", "utf8")).toContain("exit 0");
});

it("reads a direct executable using the options-only overload", () => {
  execFileSync("./script.js", { cwd: "scripts" });
  expect(readFileSync("scripts/script.js", "utf8")).toContain("exit 0");
});

it("does not infer a path from shell-dependent backslashes", () => {
  execSync("node scripts\\script.js");
  expect(readFileSync("scriptsscript.js", "utf8")).toContain("exit 0");
});

it("uses the default working directory when cwd is null", () => {
  execSync("node script.js", { cwd: null });
  expect(readFileSync("script.js", "utf8")).toContain("exit 0");
});

it("does not use a mutated argv initializer to exempt the original script", () => {
  const argv = ["script.js"];
  argv[0] = "other.js";
  execFileSync("node", argv, { cwd: "scripts" });
  expect(readFileSync("scripts/script.js", "utf8")).toContain("exit 0");
});

it("keeps argv exemptions for an array with no other uses", () => {
  const argv = ["script.js"];
  execFileSync("node", argv, { cwd: "scripts" });
  expect(readFileSync("scripts/script.js", "utf8")).toContain("exit 0");
});

it("does not exempt a path interpolated into an echo command", () => {
  const script = "config.json";
  const command = `echo ${script}`;
  execSync(command);
  expect(readFileSync(script, "utf8")).toContain("exit 0");
});

it("does not assume a PATH executable is under the child directory", () => {
  const executable = "node";
  const command = executable;
  execFileSync(command, ["script.js"], { cwd: "scripts" });
  expect(readFileSync("scripts/node", "utf8")).toContain("exit 0");
});

it("does not exempt the same variable when the child directory is unknown", () => {
  const script = "script.js";
  spawnSync("node", [script], { ...childOptions });
  expect(readFileSync(script, "utf8")).toContain("exit 0");
});

it("uses the default directory for an unshadowed undefined cwd", () => {
  execSync("node script.js", { cwd: undefined });
  expect(readFileSync("script.js", "utf8")).toContain("exit 0");
});

it("uses the value of a shadowed undefined cwd", () => {
  const undefined = "scripts";
  execSync("node script.js", { cwd: undefined });
  expect(readFileSync("scripts/script.js", "utf8")).toContain("exit 0");
  expect(readFileSync("script.js", "utf8")).toContain("exit 0");
});

it("does not exempt a multiword path in an unquoted shell interpolation", () => {
  const script = "scripts/check service.js";
  execSync(`node ${script}`);
  expect(readFileSync(script, "utf8")).toContain("exit 0");
});

it("exempts a quoted shell interpolation that names a single script", () => {
  const script = "scripts/check service.js";
  execSync(`node "${script}"`);
  expect(readFileSync(script, "utf8")).toContain("exit 0");
});

it("does not treat an argument to a non-interpreter as an executed file", () => {
  execFileSync("printf", ["%s", "config.json"], { cwd: "scripts" });
  expect(readFileSync("scripts/config.json", "utf8")).toContain("value");
});

it("only exempts the script position in interpreter argv", () => {
  spawnSync("node", ["script.js", "config.json"], { cwd: "scripts" });
  expect(readFileSync("scripts/script.js", "utf8")).toContain("exit 0");
  expect(readFileSync("scripts/config.json", "utf8")).toContain("value");
});

it("does not treat shell-enabled argv elements as exact paths", () => {
  execFileSync("node", ["config.js extra"], { cwd: "scripts", shell: true });
  expect(readFileSync("scripts/config.js extra", "utf8")).toContain("value");
});

it("preserves exact argv paths when the shell is disabled", () => {
  execFileSync("node", ["config.js extra"], { cwd: "scripts", shell: false });
  expect(readFileSync("scripts/config.js extra", "utf8")).toContain("value");
});

it("does not exempt filenames with shell-dependent substitutions", () => {
  execSync("node %SCRIPT%", { env: { ...process.env, SCRIPT: "other.js" } });
  expect(readFileSync("%SCRIPT%", "utf8")).toContain("value");
});

it("does not exempt the script from a command with an unmatched quote", () => {
  expect(() => execSync('node "script.js')).toThrow();
  expect(readFileSync("script.js", "utf8")).toContain("value");
});

it("exempts the fork module path and leaves ordinary arguments reportable", () => {
  fork("worker.js", ["config.json"], { cwd: "scripts" });
  expect(readFileSync("scripts/worker.js", "utf8")).toContain("exit 0");
  expect(readFileSync("scripts/config.json", "utf8")).toContain("value");
});

it("uses third-argument options even when spawn argv is null", () => {
  spawnSync("./script.js", null, { cwd: "scripts" });
  expect(readFileSync("scripts/script.js", "utf8")).toContain("exit 0");
  expect(readFileSync("script.js", "utf8")).toContain("exit 0");
});

it("does not exempt a verbatim Windows argv element with ambiguous boundaries", () => {
  spawnSync("node", ["check.js extra"], {
    cwd: "scripts",
    shell: false,
    windowsVerbatimArguments: true,
  });
  expect(readFileSync("scripts/check.js extra", "utf8")).toContain("value");
});

it("keeps the default cwd for a stable named execFile callback", () => {
  function done() {}
  execFile("node", ["script.js"], done);
  expect(readFileSync("script.js", "utf8")).toContain("exit 0");
});

it("does not assume an overwritten callback is still a function", () => {
  function done() {}
  done = {} as typeof done;
  execFile("node", ["script.js"], done);
  expect(readFileSync("script.js", "utf8")).toContain("exit 0");
});

it("does not exempt a module when fork evaluates code instead", () => {
  fork("worker.js", [], { cwd: "scripts", execArgv: ["-e", "process.exit(0)"] });
  expect(readFileSync("scripts/worker.js", "utf8")).toContain("exit 0");
});

it("exempts a fork module when explicitly using Node with empty execution arguments", () => {
  fork("worker.js", [], { cwd: "scripts", execPath: process.execPath, execArgv: [] });
  expect(readFileSync("scripts/worker.js", "utf8")).toContain("exit 0");
});

it("does not exempt a fork module passed to a different executable", () => {
  fork("worker.js", [], { cwd: "scripts", execPath: "/usr/bin/echo" });
  expect(readFileSync("scripts/worker.js", "utf8")).toContain("exit 0");
});

it("does not assume spawn accepts a named callback instead of options", () => {
  function done() {}
  spawnSync("node", ["script.js"], done);
  expect(readFileSync("script.js", "utf8")).toContain("exit 0");
});

it("does not treat the Node debugger subcommand as a script", () => {
  spawnSync("node", ["inspect", "worker.js"], { cwd: "scripts" });
  expect(readFileSync("scripts/inspect", "utf8")).toContain("value");
});

it("exempts an actual script named inspect when the path is explicit", () => {
  spawnSync("node", ["./inspect"], { cwd: "scripts" });
  expect(readFileSync("scripts/inspect", "utf8")).toContain("value");
});

it("does not exempt an unquoted bracket pattern", () => {
  execSync("node scripts/[ab].js");
  expect(readFileSync("scripts/[ab].js", "utf8")).toContain("value");
});

it("exempts a quoted filename with brackets", () => {
  execSync('node "scripts/[ab].js"');
  expect(readFileSync("scripts/[ab].js", "utf8")).toContain("value");
});

it("does not exempt unquoted brace expansions or ranges", () => {
  execSync("node scripts/{a,b}.js", { shell: "/bin/bash" });
  execSync("node scripts/{1..3}.js", { shell: "/bin/bash" });
  expect(readFileSync("scripts/{a,b}.js", "utf8")).toContain("value");
  expect(readFileSync("scripts/{1..3}.js", "utf8")).toContain("value");
});

it("exempts a quoted filename with braces", () => {
  execSync('node "scripts/{a,b}.js"');
  expect(readFileSync("scripts/{a,b}.js", "utf8")).toContain("value");
});

it("does not treat an option-like fork module as an executed path", () => {
  fork("-e", ["process.exit(0)"], { cwd: "scripts", execArgv: [] });
  expect(readFileSync("scripts/-e", "utf8")).toContain("value");
});

it("exempts an explicit fork module path beginning with a dash", () => {
  fork("./-e", [], { cwd: "scripts", execArgv: [] });
  expect(readFileSync("scripts/-e", "utf8")).toContain("value");
});

it("uses an unchanged file URL cwd", () => {
  const cwd = new URL("./scripts/", import.meta.url);
  execSync("node script.js", { cwd });
  expect(readFileSync(new URL("./scripts/script.js", import.meta.url), "utf8")).toContain("value");
});

it("does not exempt a script from a URL cwd whose pathname was changed", () => {
  const cwd = new URL("./scripts/", import.meta.url);
  const location = cwd;
  location.pathname = "/other/";
  execSync("node script.js", { cwd });
  expect(readFileSync(new URL("./scripts/script.js", import.meta.url), "utf8")).toContain("value");
});

it("exempts an unchanged URL passed to fork", () => {
  const modulePath = new URL("./scripts/worker.js", import.meta.url);
  fork(modulePath, [], { execArgv: [] });
  expect(readFileSync(new URL("./scripts/worker.js", import.meta.url), "utf8")).toContain("value");
});

it("does not exempt the original file of a changed fork module URL", () => {
  const modulePath = new URL("./scripts/worker.js", import.meta.url);
  modulePath.pathname = "/other/worker.js";
  fork(modulePath, [], { execArgv: [] });
  expect(readFileSync(new URL("./scripts/worker.js", import.meta.url), "utf8")).toContain("value");
});

it("allows a dash-prefixed script after Node's option delimiter", () => {
  spawnSync("node", ["--", "-worker.js"], { cwd: "scripts" });
  expect(readFileSync("scripts/-worker.js", "utf8")).toContain("value");
});

it("does not treat redirected stdin as a filename after the delimiter", () => {
  spawnSync("node", ["--", "-"], { cwd: "scripts" });
  expect(readFileSync("scripts/-", "utf8")).toContain("value");
});

it("allows apostrophes in double-quoted script paths", () => {
  execSync(`node "scripts/o'connor.js"`);
  expect(readFileSync("scripts/o'connor.js", "utf8")).toContain("value");
});

it("allows a script run through a supported shell", () => {
  execSync("node scripts/worker.js", { shell: "/bin/sh" });
  expect(readFileSync("scripts/worker.js", "utf8")).toContain("value");
});

it("does not exempt a script passed to an unsupported shell", () => {
  execSync("node scripts/worker.js", { shell: "/bin/echo" });
  expect(readFileSync("scripts/worker.js", "utf8")).toContain("value");
});

it("does not split an unquoted nonbreaking space into shell arguments", () => {
  execSync("node scripts/check\u00a0service.js", { shell: "/bin/bash" });
  expect(readFileSync("scripts/check", "utf8")).toContain("value");
});

it("allows nonbreaking spaces in double-quoted paths", () => {
  execSync('node "scripts/check\u00a0service.js"', { shell: "/bin/bash" });
  expect(readFileSync("scripts/check\u00a0service.js", "utf8")).toContain("value");
});

it("honors the Node module argument when fork ignores shell", () => {
  fork("worker.js", [], { cwd: "scripts", execArgv: [], shell: true });
  expect(readFileSync("scripts/worker.js", "utf8")).toContain("value");
});

it("does not treat a Bash option as an executable path", () => {
  execSync("bash +x scripts/check.sh", { cwd: "scripts" });
  expect(readFileSync("scripts/+x", "utf8")).toContain("value");
});

it("allows a literal plus-prefixed filename after the shell delimiter", () => {
  execSync("bash -- +x", { cwd: "scripts" });
  expect(readFileSync("scripts/+x", "utf8")).toContain("value");
});

it("allows a literal plus-prefixed filename with Node", () => {
  execSync("node +x", { cwd: "scripts" });
  expect(readFileSync("scripts/+x", "utf8")).toContain("value");
});

it("does not treat a shell assignment as an executable path", () => {
  execSync("CONFIG=./config.json true", { shell: "/bin/bash" });
  expect(readFileSync("CONFIG=./config.json", "utf8")).toContain("value");
});

it("keeps Node's debugger subcommand after the option delimiter", () => {
  spawnSync("node", ["--", "inspect", "worker.js"], { cwd: "scripts" });
  expect(readFileSync("scripts/inspect", "utf8")).toContain("value");
});

it("uses Node program arguments for the Windows interpreter name", () => {
  spawnSync("node.exe", ["worker.js"]);
  expect(readFileSync("worker.js", "utf8")).toContain("worker");
});
