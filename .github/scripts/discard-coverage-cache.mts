import { readdirSync, readFileSync, rmSync } from "node:fs";
import { basename, join, relative, sep } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

function isCacheExtractor(args, workspace, runnerTemp) {
  const [program, mode, archive, absolute, changeDir, directory, compressor, command] = args;
  if (
    args.length !== 8 ||
    basename(program || "") !== "tar" ||
    mode !== "-xf" ||
    absolute !== "-P" ||
    changeDir !== "-C" ||
    directory !== workspace ||
    compressor !== "--use-compress-program" ||
    command !== "unzstd"
  )
    return false;
  const [folder, file, extra] = relative(runnerTemp, archive).split(sep);
  return /^[0-9a-f-]{36}$/i.test(folder) && file === "cache.tzst" && extra === undefined;
}

function readArgs(pid) {
  try {
    return readFileSync(join("/proc", pid, "cmdline"), "utf8")
      .split("\0")
      .slice(0, -1);
  } catch (error) {
    if (["EACCES", "EPERM", "ENOENT", "ESRCH"].includes(error.code)) return [];
    throw error;
  }
}

async function stopExtractors(workspace, runnerTemp) {
  const signalled = [];
  for (const pid of readdirSync("/proc").filter((entry) => /^[1-9]\d*$/.test(entry))) {
    if (!isCacheExtractor(readArgs(pid), workspace, runnerTemp)) continue;
    try {
      process.kill(Number(pid), "SIGKILL");
      signalled.push(pid);
    } catch (error) {
      if (error.code !== "ESRCH") throw error;
    }
  }
  // The command line is empty once a killed process stops, even if it is still a zombie.
  const deadline = performance.now() + 10_000;
  let active = signalled;
  while (active.length > 0) {
    active = active.filter((pid) => isCacheExtractor(readArgs(pid), workspace, runnerTemp));
    if (active.length === 0) break;
    if (performance.now() >= deadline)
      throw new Error(`Coverage cache extractors still running: ${active.join(", ")}`);
    await delay(50);
  }
  for (const pid of signalled)
    console.log(`Stopped unfinished coverage cache extraction (PID ${pid})`);
}

async function discard(env = process.env, kind = process.argv[2] || "coverage") {
  const layouts = {
    coverage: { targetSuffix: "target/coverage/target", inputs: "nm-coverage-cargo-inputs" },
    "merge-queue": {
      targetSuffix: "target/merge-queue/target",
      inputs: "nm-merge-queue-cargo-inputs",
    },
  };
  const layout = layouts[kind];
  if (!layout) throw new Error(`Unknown cache discard layout: ${kind}`);
  const { GITHUB_WORKSPACE: workspace, RUNNER_TEMP: runnerTemp, CARGO_TARGET_DIR: target } = env;
  if (!workspace || !runnerTemp || target !== join(workspace, layout.targetSuffix))
    throw new Error(`Expected the hosted Rust ${kind} workspace and target`);
  await stopExtractors(workspace, runnerTemp);
  for (const path of [
    join(target, "debug"),
    join(target, ".rustc_info.json"),
    join(runnerTemp, layout.inputs),
  ]) {
    rmSync(path, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

if (import.meta.main) {
  discard().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
export { discard, isCacheExtractor };
