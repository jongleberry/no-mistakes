const { readdirSync, readFileSync, rmSync } = require("node:fs");
const { basename, join, relative, sep } = require("node:path");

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

function stopExtractors(workspace, runnerTemp) {
  for (const pid of readdirSync("/proc").filter((entry) => /^[1-9]\d*$/.test(entry))) {
    let args;
    try {
      args = readFileSync(join("/proc", pid, "cmdline"), "utf8").split("\0");
    } catch (error) {
      if (["EACCES", "EPERM", "ENOENT", "ESRCH"].includes(error.code)) continue;
      throw error;
    }
    args.pop();
    if (!isCacheExtractor(args, workspace, runnerTemp)) continue;
    try {
      process.kill(Number(pid), "SIGKILL");
      console.log(`Stopped unfinished coverage cache extraction (PID ${pid})`);
    } catch (error) {
      if (error.code !== "ESRCH") throw error;
    }
  }
}

function discard(env = process.env) {
  const { GITHUB_WORKSPACE: workspace, RUNNER_TEMP: runnerTemp, CARGO_TARGET_DIR: target } = env;
  if (!workspace || !runnerTemp || target !== join(workspace, "target/coverage/target"))
    throw new Error("Expected the hosted Rust coverage workspace and target");
  stopExtractors(workspace, runnerTemp);
  for (const path of [
    join(target, "debug"),
    join(target, ".rustc_info.json"),
    join(runnerTemp, "nm-coverage-cargo-inputs"),
  ]) {
    rmSync(path, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

if (require.main === module) discard();
module.exports = { isCacheExtractor };
