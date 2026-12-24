// Subcommands that run or build the file they are given.
Bun.spawn(["vitest", "bench", "s/sub-vitest.bench.ts"]);
Bun.spawn(["vitest", "dev", "s/sub-vitest-dev.test.ts"]);
Bun.spawn(["vitest", "list", "s/sub-vitest-list.test.ts"]);
Bun.spawn(["vitest", "doctor", "s/sub-vitest-doctor.test.ts"]);
Bun.spawn(["deno", "serve", "s/sub-deno-serve.ts"]);
Bun.spawn(["deno", "bench", "s/sub-deno-bench.ts"]);
Bun.spawn(["deno", "watch", "s/sub-deno-watch.ts"]);
Bun.spawn(["deno", "compile", "-o", "./dist/app", "s/sub-deno-compile.ts"]);
Bun.spawn(["deno", "bundle", "--output", "./dist/out.js", "s/sub-deno-bundle.ts"]);
Bun.spawn(["deno", "transpile", "s/sub-deno-transpile.ts"]);
Bun.spawn(["deno", "install", "-g", "s/sub-deno-install.ts"]);
Bun.spawn(["node", "inspect", "s/sub-node-inspect.mjs"]);

// These only read the file, or take a name.
Bun.spawn(["deno", "lint", "s/q-read.ts"]);
Bun.spawn(["deno", "check", "s/q-read.ts"]);
Bun.spawn(["deno", "fmt", "s/q-read.ts"]);
Bun.spawn(["deno", "doc", "s/q-read.ts"]);
Bun.spawn(["vitest", "init", "s/q-read.ts"]);
