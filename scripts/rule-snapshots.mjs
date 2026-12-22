// Runs a test filter across every integration suite and fails when nothing ran.
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export function main(
  argv,
  { runner = spawnSync, stdout = process.stdout, stderr = process.stderr } = {},
) {
  // pnpm forwards a leading `--` separator into script arguments.
  const args = argv[0] === "--" ? argv.slice(1) : argv;
  if (!args.length || args[0].startsWith("-")) {
    stderr.write("usage: pnpm run snapshots -- <filter> [libtest args...]\n");
    return 2;
  }
  const result = runner(
    "cargo",
    ["test", "--locked", "-p", "no-mistakes", "--test", "suite_*", "--", ...args],
    {
      cwd: root,
      encoding: "utf8",
      stdio: ["inherit", "pipe", "inherit"],
      maxBuffer: 256 * 1024 * 1024,
    },
  );
  if (result.stdout) stdout.write(result.stdout);
  if (result.error) {
    stderr.write(`error: failed to run cargo: ${result.error.message}\n`);
    return 1;
  }
  if (result.status !== 0) return result.status ?? 1;
  const ran = [...result.stdout.matchAll(/^test result: \w+\. (\d+) passed; (\d+) failed;/gm)];
  if (ran.every(([, passed, failed]) => passed === "0" && failed === "0")) {
    stderr.write(`error: filter "${args[0]}" ran 0 tests\n`);
    return 1;
  }
  return 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  process.exitCode = main(process.argv.slice(2));
}
