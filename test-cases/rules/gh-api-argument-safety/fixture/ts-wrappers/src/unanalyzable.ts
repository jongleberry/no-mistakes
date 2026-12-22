import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { runGhApi } from "./helpers/exec-wrapper";

const execFileAsync = promisify(execFile);

declare const endpoint: string;
declare const method: string;
declare const extra: string[];
declare const dynamicArgs: string[];

export async function runUnanalyzable() {
  const mutatedArgs = ["api", "repos/a/b/issues?page=2"];
  mutatedArgs.push("-X", "GET");
  await execFileAsync("gh", mutatedArgs);
  await execFileAsync("gh", ["api", endpoint]);
  await execFileAsync("gh", ["api", `${endpoint}`]);
  await execFileAsync("gh", ["api", ...extra, "repos/a/b/issues"]);
  await execFileAsync("gh", ["api", "repos/a/b/issues", "-F", "page=2", "-X", method]);
  await runGhApi(dynamicArgs);
  // Other program with dynamic array stays quiet
  await execFileAsync("git", dynamicArgs);
}
