import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { glob } from "fast-glob";
export async function countFiles(root: string, pattern: string) {
  return (await glob(pattern, { cwd: root })).length;
}

export async function globWithFixtureCwd(pattern: string) {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  return glob(pattern, { cwd: join(root, "fixtures") });
}

export function globResolvedPattern(pattern: string, cwd: string) {
  return glob(resolve(pattern), { cwd });
}

export function globWithJoinedCwd(pattern: string, root: string, subdir: string) {
  return glob(pattern, { cwd: join(root, subdir) });
}

export function globWithOwnedPattern(pattern: string, cwd: string) {
  return glob(pattern, { cwd });
}
