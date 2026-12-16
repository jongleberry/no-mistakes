import { globSync } from "node:fs";
import { join } from "node:path";

function scan(pattern: string) {
  globSync(pattern);
}

function stage0(dir: string) {
  stage1(join(dir, "a"));
  stage1(join(dir, "b"));
}

function stage1(dir: string) {
  stage2(join(dir, "a"));
  stage2(join(dir, "b"));
}

function stage2(dir: string) {
  stage3(join(dir, "a"));
  stage3(join(dir, "b"));
}

function stage3(dir: string) {
  scan(join(dir, "*.txt"));
}

export function visit(dir: string) {
  stage0(dir);
}
