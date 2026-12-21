import { exec, execSync, execFile, execFileSync, fork, spawn, spawnSync } from "node:child_process";
import { tool } from "./tool";

declare const args: string[];
exec(tool);
execSync(tool);
execFile(tool, args);
execFileSync(tool);
fork(tool);
spawn("pnpm", ["exec", ...args]);
spawnSync("npm", ["exec", "--", tool]);
Bun.spawn(["npx", "-y", tool]);
Bun.spawnSync({ cmd: ["bunx", tool] });
execFile("yarn", ["exec", tool]);
spawn("pnpm", ["exec", "npx", tool]);
spawn("widget-preview && $TOOL", { shell: true });
await Bun.$`widget-preview && ${tool}`;
await Bun.$`widget-preview && npx ${tool}`;

exec("widget-preview && widget-render");
await Bun.$`widget-preview && widget-render ${tool}`;
await Bun.$`widget-preview && ${"$__expr"}`;

// Known unrelated commands may consume dynamic data.
execFile("widget-preview", args);
fork("widget-worker.js", args);
spawn("pnpm", ["exec", "widget-preview", ...args]);
spawnSync("npm", ["install", tool]);
Bun.spawn(["npx", "widget-render", tool]);
exec("widget-preview && 'literal-tool'");

declare const dir: string;
declare const filter: string;
spawn("pnpm", ["--dir", dir, "exec", "widget-audit", "check"]);
spawn("pnpm", ["--filter", filter, "exec", tool]);
spawn("npx", ["--package", filter, tool]);
spawn("yarn", ["--cwd", dir, tool]);
spawn("npm", ["--workspace", filter, "exec", tool]);
