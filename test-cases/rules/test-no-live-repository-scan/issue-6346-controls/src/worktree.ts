import { glob } from "fast-glob";
export async function countFiles(root: string, pattern: string) {
  return (await glob(pattern, { cwd: root })).length;
}
