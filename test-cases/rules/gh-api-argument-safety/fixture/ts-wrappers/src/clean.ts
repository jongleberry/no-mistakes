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

export async function runClean() {
  await execFileAsync("gh", ["api", "-X", "GET", "repos/a/b/issues", "-F", "page=2"]);
  await execFileAsync("gh", ["api", "--input", "body.json", "-X", "POST", "repos/a/b/issues"]);
  await execFileAsync("gh", ["api", "graphql", "-f", "query=query { viewer { login } }"]);
  await spawnAsync("gh", ["api", "-X", "GET", "repos/a/b/issues", "-F", "page=2"]);
  await execa("gh", ["api", "-X", "GET", "repos/a/b/issues", "-F", "page=2"]);
  execaSync("gh", ["api", "--method", "GET", "repos/a/b/issues", "-f", "page=2"]);
  const goodArgs = ["api", "-X", "GET", "repos/a/b/issues", "-F", "page=2"];
  await execFileAsync("gh", goodArgs);
  await execFileAsync("gh", ["api", "-X", "GET", `repos/${owner}/${repo}/issues`, "-F", "page=2"]);
  await runExec("gh", ["api", "-X", "GET", "repos/a/b/issues", "--raw-field", "page=2"]);
  await runGh(["api", "-X", "GET", "repos/a/b/issues", "-F", "page=2"]);
  await runGhApi(["-X", "GET", "repos/a/b/issues", "-F", "page=2"]);
  await configuredExec("gh", ["api", "-X", "GET", "repos/a/b/issues", "-F", "page=2"]);
  await configuredGhApi(["-X", "GET", "repos/a/b/issues", "-F", "page=2"]);
  // Non-api gh command and other program stay quiet
  await execFileAsync("gh", ["pr", "list", "--limit", "5"]);
  await execFileAsync("git", ["api", "repos/a/b/issues?page=2"]);
}

export function shadowed(execFileAsync: (cmd: string, args: string[]) => void) {
  execFileAsync("gh", ["api", "repos/a/b/issues?page=2"]);
}
