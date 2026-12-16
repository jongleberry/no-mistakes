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
  stage4(join(dir, "a"));
  stage4(join(dir, "b"));
}

function stage4(dir: string) {
  stage5(join(dir, "a"));
  stage5(join(dir, "b"));
}

function stage5(dir: string) {
  stage6(join(dir, "a"));
  stage6(join(dir, "b"));
}

function stage6(dir: string) {
  stage7(join(dir, "a"));
  stage7(join(dir, "b"));
}

function stage7(dir: string) {
  stage8(join(dir, "a"));
  stage8(join(dir, "b"));
}

function stage8(dir: string) {
  stage9(join(dir, "a"));
  stage9(join(dir, "b"));
}

function stage9(dir: string) {
  stage10(join(dir, "a"));
  stage10(join(dir, "b"));
}

function stage10(dir: string) {
  stage11(join(dir, "a"));
  stage11(join(dir, "b"));
}

function stage11(dir: string) {
  stage12(join(dir, "a"));
  stage12(join(dir, "b"));
}

function stage12(dir: string) {
  scan(join(dir, "*.txt"));
}

export function visit(dir: string) {
  stage0(dir);
}
