import { globSync, readdirSync } from "node:fs";

export function scan() {
  readdirSync(process.env.LONG_ROOT ?? "");
  readdirSync(process.env.SHORT_ROOT ?? "");
  globSync(process.env.LATE_ROOT!);
  globSync(process.env.EARLY_ROOT!);
  readdirSync(process.env.LATE_ROOT!);
  readdirSync(process.env.JOIN_ROOT!);
  globSync("*.json", { cwd: process.env.LATE_ROOT });
  globSync("*.json", { cwd: "suites/case?/fixtures" });
}
