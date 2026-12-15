import { globSync } from "node:fs";
import { join } from "node:path";

function scan(cwd: string, pattern: string) {
  return globSync(pattern, { cwd });
}

function countFiles(cwd: string, pattern: string) {
  return globSync(pattern, { cwd }).length;
}

export function scanThroughJoin(root: string, suffix: string) {
  return countFiles(join(root, suffix), "*.txt");
}

export function scanThroughParameter(root: string) {
  return scan(root, "*.txt");
}

function scanFixture(cwd: string, pattern: string) {
  return globSync(pattern, { cwd });
}

export function scanThroughFixture(root: string) {
  return scanFixture(join(root, "fixtures"), "*.txt");
}

function scanWhole(pattern: string) {
  return globSync(pattern);
}

export function scanCanceledGlob(root: string) {
  return scanWhole(join(root, "data", "..", "*.txt"));
}

export function scanEscapedGlob(root: string) {
  return scanWhole(join(root, "..", "*.txt"));
}

function scanLinkedWhole(pattern: string) {
  return globSync(pattern);
}

export function scanLinkedGlob(root: string) {
  return scanLinkedWhole(join(root, "scratch", "..", "checkout", "*.json"));
}

function scanLinkedWildcardWhole(pattern: string) {
  return globSync(pattern, { followSymlinks: true });
}

export function scanLinkedWildcardGlob(root: string) {
  return scanLinkedWildcardWhole(join(root, "scratch", "..", "c*", "*.json"));
}

function scanBangWhole(pattern: string) {
  return globSync(pattern);
}

export function scanBangGlob(root: string) {
  return scanBangWhole(join(root, "data/!cache", "*.txt"));
}

function scanNegatedWhole(pattern: string) {
  return globSync(pattern);
}

export function scanNegatedGlob(root: string) {
  return scanNegatedWhole(join(root, "!data", "*.txt"));
}

function scanNestedWhole(pattern: string) {
  return globSync(pattern, { followSymlinks: true });
}

function forwardNestedWhole(root: string) {
  return scanNestedWhole(join(root, "i*", "*.json"));
}

export function scanNestedLinkedGlob(root: string) {
  return forwardNestedWhole(join(root, "outer"));
}

function scanJoinedWildcardWhole(root: string) {
  return globSync(join(root, "c*", "*.json"), { followSymlinks: true });
}

export function scanNestedJoinedWildcardGlob(root: string) {
  return scanJoinedWildcardWhole(join(root, "outer"));
}

function scanJoinedCleanWhole(root: string) {
  return globSync(join(root, "data", "*.json"), { followSymlinks: true });
}

export function scanNestedJoinedCleanGlob(root: string) {
  return scanJoinedCleanWhole(join(root, "outer"));
}
