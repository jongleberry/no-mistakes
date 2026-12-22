import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);

export function runExec(cmd: string, args: string[]) {
  return execFileAsync(cmd, args);
}

export function runGh(args: string[]) {
  return execFileAsync("gh", args);
}

export function runGhApi(args: string[]) {
  return execFileAsync("gh", ["api", ...args]);
}
