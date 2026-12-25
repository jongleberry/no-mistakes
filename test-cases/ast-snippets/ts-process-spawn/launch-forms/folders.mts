import { exec, execSync, spawn } from "node:child_process";
import { join } from "node:path";

declare const flags: string;
// Every file a launch names is read from the folder its flag moves to.
spawn("uv", ["run", "--directory", "./s/moved", "python", "uv-directory.py"]);
spawn("uv", ["--directory=s/moved", "run", "python", "uv-equals.py"]);
spawn("env", ["--chdir=s/moved", "node", "env-chdir.mjs"]);
spawn("env", ["-C", "s/moved", "node", "env-short.mjs"]);
spawn("env", ["-Cs/moved", "node", "env-attached.mjs"]);
spawn("pnpm", ["-C", "s/moved", "exec", "node", "pnpm-short.mjs"]);
spawn("pnpm", ["--dir=s/moved", "exec", "node", "pnpm-dir.mjs"]);
spawn("yarn", ["--cwd", "s/moved", "node", "yarn-cwd.mjs"]);
spawn("bunx", ["--cwd=s/moved", "tsx", "bunx-cwd.ts"]);
spawn("bun", ["x", "--cwd", "s/moved", "tsx", "bun-x-cwd.ts"]);
spawn("bun", ["--cwd", "s/moved", "bun-cwd.ts"]);
spawn("bun", ["run", "--cwd=s/moved", "bun-run-cwd.ts"]);
// Folders add up across programs; one program's last flag counts.
spawn("env", ["-C", "s", "uv", "run", "--directory", "moved/deep", "python", "nested.py"]);
spawn("pnpm", ["-C", "s/q-first", "-C", "s/moved", "exec", "node", "last.mjs"]);
// A preload follows the folder too.
spawn("pnpm", ["-C", "s/moved", "exec", "node", "--import", "./preload.mjs", "preloaded.mjs"]);
// The folder is read from the launch's own cwd.
spawn("env", ["-C", "moved", "node", "launch-cwd.mjs"], { cwd: "./s" });
execSync("pnpm -C s/moved exec node exec-pnpm.mjs");
exec("FOO=1 uv run --directory=s/moved python exec-uv.py");
execSync("bun --cwd s/moved run exec-bun.ts");
Bun.spawn(["timeout", "10", "env", "-C", "s/moved", "node", "wrapped.mjs"]);
// A computed flag is not the script, and the folder stays readable.
execSync(`pnpm -C s/moved exec node ${flags} computed-flag.mjs`);
