import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import glob from "fast-glob";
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

export function globWithRedirectedCwd(cwd: string, pattern: string) {
  return glob(pattern, { cwd });
}

export async function globWithLocalRedirect(pattern: string) {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  const path = { join: (_root: string) => "src" };
  return glob(pattern, { cwd: path.join(root) });
}

export function globWithDefaultRedirect(pattern: string, root: string, cwd = path.join(root)) {
  return glob(pattern, { cwd });
}

const path = { join: (_root: string) => "src" };
