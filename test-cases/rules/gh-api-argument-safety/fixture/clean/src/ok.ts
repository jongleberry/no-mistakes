import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);

export async function runOk() {
  await execFileAsync("gh", ["api", "-X", "GET", "repos/a/b/issues", "-F", "page=2"]);
  await execFileAsync("gh", ["api", "--input", "body.json", "-X", "POST", "repos/a/b/issues"]);
  await execFileAsync("gh", ["pr", "list"]);
}
