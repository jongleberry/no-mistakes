import { globSync } from "node:fs";

export function fromEnvironment() {
  globSync(process.env.SAMPLE_ROOT!);
  globSync("*.json", { cwd: process.env.SAMPLE_ROOT });
}
