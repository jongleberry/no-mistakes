import { globSync, readdirSync } from "node:fs";
import { directory } from "./directory.js";

export function scan() {
  readdirSync(process.env.LONG_ROOT ?? "");
  readdirSync(process.env.SHORT_ROOT ?? "");
  globSync(process.env.LATE_ROOT!);
  globSync(process.env.EARLY_ROOT!);
  readdirSync(process.env.LATE_ROOT!);
  readdirSync(process.env.JOIN_ROOT!);
  globSync("*.json", { cwd: process.env.LATE_ROOT });
  globSync("*.json", { cwd: "suites/case?/fixtures" });
  globSync(directory());
  globSync("*.json", { cwd: directory() });
  globSync(process.env.CLASS_ROOT!);
  globSync(process.env.BRACE_ROOT!);
  globSync("*.json", { cwd: process.env.CLASS_ROOT });
  readdirSync(process.env.CHILD_ROOT!);
}
