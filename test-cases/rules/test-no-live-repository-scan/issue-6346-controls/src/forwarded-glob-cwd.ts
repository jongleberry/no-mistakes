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
