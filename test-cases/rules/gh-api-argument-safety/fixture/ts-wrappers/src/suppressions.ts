import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);

export async function runSuppressed() {
  // no-mistakes-disable-next-line gh-api-argument-safety -- reviewed legacy fixture
  await execFileAsync("gh", ["api", "repos/a/b/issues?page=2"]);
  await execFileAsync("gh", ["api", "repos/a/b/issues", "-F", "page=2"]); // no-mistakes-disable-line gh-api-argument-safety -- reviewed legacy fixture
  await execFileAsync("gh", ["api", "repos/a/b/issues?page=3"]);
}
