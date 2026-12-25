import { exec, spawn } from "node:child_process";

// `-w` takes no value for pnpm, and names a workspace for npm.
spawn("pnpm", ["-w", "node", "--import", "./s/pnpm-w-preload.mjs", "s/pnpm-w.mjs"]);
spawn("npm", ["exec", "-w", "s/q-workspace.mjs", "--", "node", "s/npm-w.mjs"]);
// `-p` takes no value for npm, and names a package for npx.
spawn("npm", ["exec", "-p", "s/npm-p.mjs"]);
spawn("npx", ["-p", "s/q-package.mjs", "tsx", "s/npx-p.ts"]);
spawn("pnpm", ["--env-file", "s/q-runner.env", "exec", "node", "s/pnpm-env.mjs"]);
spawn("uv", ["run", "--env-file", "s/q-runner.env", "python", "s/uv-env.py"]);
spawn("env", ["-u", "FOO", "node", "s/env-unset.mjs"]);
spawn("bun", ["x", "--bun", "tsx", "s/bun-x-flag.ts"]);
spawn("bun", ["x", "-p", "s/q-package.mjs", "tsx", "s/bun-x-package.ts"]);
// A command string skips the same values.
exec("uv run --env-file s/q-runner.env python s/uv-string.py");
