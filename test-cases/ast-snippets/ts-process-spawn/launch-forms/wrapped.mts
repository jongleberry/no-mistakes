import { spawn } from "node:child_process";

declare const mb: number;
declare const ms: number;

// In a Bun array, `process.execPath` is Bun.
Bun.spawn([process.execPath, "run", "s/w-exec-run.ts"]);
Bun.spawn([process.execPath, "test", "s/w-exec-test.test.ts"]);
Bun.spawn([process.execPath, "build", "./s/w-exec-build.ts"]);
Bun.spawnSync({ cmd: [process.execPath, "run", "s/w-exec-object.ts"] });

// A runner in front of a known runtime.
Bun.spawn(["cross-env", "NODE_ENV=test", "node", "s/w-cross-env.ts"]);
Bun.spawn(["timeout", "10", "node", "s/w-timeout.ts"]);
Bun.spawn(["c8", "node", "s/w-c8.ts"]);
Bun.spawn(["dotenv", "--", "node", "s/w-dotenv.ts"]);
Bun.spawn(["bundle", "exec", "ruby", "s/w-bundle.rb"]);
Bun.spawn(["npx", "cross-env", "A=1", "node", "s/w-npx-cross.ts"]);
Bun.spawn(["uv", "run", "python", "s/w-uv-python.py"]);
Bun.spawn(["uv", "run", "--with", "requests", "s/w-uv.py"]);

// Programs that run the script they are given.
Bun.spawn(["vite-node", "-c", "s/w-vite.config.ts", "s/w-vite-node.ts"]);
Bun.spawn(["nodemon", "--watch", "./s", "-e", "ts", "s/w-nodemon.ts"]);
Bun.spawn(["esno", "s/w-esno.ts"]);
Bun.spawn(["jiti", "s/w-jiti.ts"]);
Bun.spawn(["zx", "s/w-zx.mjs"]);
Bun.spawn(["babel-node", "s/w-babel.js"]);
Bun.spawn(["ts-node-dev", "s/w-ts-node-dev.ts"]);
Bun.spawn(["ts-node-esm", "s/w-ts-node-esm.ts"]);
spawn("vite-node", ["s/w-spawn-vite-node.ts"]);

// A value known only at run time does not hide the script.
Bun.spawn(["node", "--max-old-space-size", String(mb), "s/w-memory.ts"]);
Bun.spawn(["bun", "test", "--timeout", String(ms), "s/w-bun-test.test.ts"]);
