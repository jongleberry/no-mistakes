import { spawn } from "node:child_process";

export function start(dir: string) {
  spawn("env", ["-C", dir, "node", "helped.mjs"]);
}
