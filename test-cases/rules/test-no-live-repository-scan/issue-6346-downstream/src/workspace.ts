import { globSync } from "tinyglobby";

export function countFiles(worktreeRoot: string, pattern: string) {
  return globSync([pattern], { cwd: worktreeRoot }).length;
}
