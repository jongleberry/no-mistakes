import { execFile, execFileSync, execSync, fork, spawn, spawnSync } from "node:child_process";

declare const args: string[];

spawn("node", ["s/spawn-node.mjs"]);
execFile("node", ["s/exec-file-node.mjs"]);
spawnSync("node", ["s/spawn-sync-node.mjs"]);
spawnSync("s/spawn-sync-direct.mjs", []);
execFileSync("node", ["s/exec-file-sync.mjs"]);
execSync("node s/exec-sync.mjs");
spawn(process.execPath, ["s/exec-path.mjs"]);
spawn("node", ["--enable-source-maps", "s/leading-flag.mjs"]);
spawn("node", ["--stack-trace-limit", "10", "s/unlisted-value.mjs"]);
spawn("node", ["--", "s/after-dash-dash.mjs"]);
spawn("npx", ["tsx", "s/npx-tsx.mjs"]);
spawn("npx", ["--yes", "tsx", "s/npx-yes.mjs"]);
spawn("node", ["s/cwd-array.mjs"], { cwd: "apps/site" });
spawnSync("s/cwd-no-array.mjs", { cwd: "apps/site" });
execFileSync("node", args, { cwd: "apps/site" });
fork("s/cwd-fork.mjs", { cwd: "apps/site" });
spawn("node", ["--import", "./s/preload-import.mjs", "s/preload-main.mjs"]);
spawn("node", ["-r", "./s/preload-require.cjs", "s/require-main.mjs"]);
execSync("node --import ./s/string-preload.mjs s/string-main.mjs");
execSync("node --loader=./s/attached-loader.mjs s/attached-main.mjs");
spawn("node", ["--require", "./s/preload-before-eval.cjs", "-e", "s/q-eval.mjs"]);
