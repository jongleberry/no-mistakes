import { exec, execSync, spawn } from "node:child_process";
import { join } from "node:path";

// The folder cannot be read, so no file is named.
declare const dir: string;
spawn("uv", ["run", "--directory", dir, "python", "uv-directory.py"]);
spawn("uv", ["run", `--directory=${dir}`, "python", "uv-directory.py"]);
spawn("pnpm", ["-C", `${dir}/s`, "exec", "node", "q-unreadable.mjs"]);
spawn("env", ["--chdir", join(dir, "s"), "node", "q-unreadable.mjs"]);
spawn("yarn", ["--cwd", "/srv/app", "node", "q-unreadable.mjs"]);
execSync(`pnpm -C ${dir} exec node q-unreadable.mjs`);
execSync(`pnpm --dir=${dir}/s exec node q-unreadable.mjs`);
exec("env -C $DIR node q-unreadable.mjs");
Bun.spawn(["bun", "--cwd", dir, "q-unreadable.mjs"]);
Bun.spawn(["timeout", "10", "env", "-C", dir, "node", "q-unreadable.mjs"]);
execSync(`pnpm -Cpackages/${dir} exec node q-unreadable.mjs`);
Bun.spawn(["env", `-Cpackages/${dir}`, "node", "q-unreadable.mjs"]);
exec("env -C $(cd x && pwd) node q-unreadable.mjs");
