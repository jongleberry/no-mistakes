import { execFile, spawn } from "node:child_process";
import { promisify, promisify as toAsync } from "node:util";
import { execa, execaSync } from "execa";
import { runExec, runGh, runGhApi } from "./helpers/exec-wrapper";
import { configuredExec, configuredGhApi } from "./helpers/configured-wrapper";

const execFileAsync = promisify(execFile);
const p = toAsync;
const spawnAsync = p(spawn);

declare const owner: string;
declare const repo: string;

export async function runUnsafe() {
  // Issue examples
  await execFileAsync("gh", ["api", "repos/a/b/issues?page=2"]);
  await execFileAsync("gh", ["api", "repos/a/b/issues", "-F", "page=2"]);
  // Promisify with alias on spawn
  await spawnAsync("gh", ["api", "repos/a/b/issues?page=2"]);
  // execa / execaSync
  await execa("gh", ["api", "repos/a/b/issues?page=2"]);
  execaSync("gh", ["api", "repos/a/b/issues", "-f", "page=2"]);
  // Unmutated const argument array
  const badArgs = ["api", "repos/a/b/issues?page=2"];
  await execFileAsync("gh", badArgs);
  // Template path
  await execFileAsync("gh", ["api", `repos/${owner}/${repo}/issues?page=2`]);
  await execFileAsync("gh", ["api", `repos/${owner}/${repo}/issues`, "--field", "page=2"]);
  // Imported wrappers
  await runExec("gh", ["api", "repos/a/b/issues", "--raw-field", "page=2"]);
  await runGh(["api", "repos/a/b/issues?page=2"]);
  await runGhApi(["repos/a/b/issues", "-F", "page=2"]);
  // Configured module/export wrappers
  await configuredExec("gh", ["api", "repos/a/b/issues?page=2"]);
  await configuredGhApi(["repos/a/b/issues", "-F", "page=2"]);
}
