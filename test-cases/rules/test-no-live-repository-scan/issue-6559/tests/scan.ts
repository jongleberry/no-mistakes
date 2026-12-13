import { globSync } from "node:fs";

export function fromEnvironment() {
  globSync(process.env.SAMPLE_ROOT!);
  globSync("*.json", { cwd: process.env.SAMPLE_ROOT });
}
import { glob } from "fast-glob";
export function packageEnvironment() {
  glob(process.env.GROUP_ROOT!);
  globSync(process.env.GROUP_ROOT!);
}
