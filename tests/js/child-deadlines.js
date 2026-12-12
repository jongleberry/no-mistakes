const { spawnSync } = require("node:child_process");
const { once } = require("node:events");

// Forked fixtures must never hang a test file: every IPC result and exit wait
// carries an event deadline, and teardown terminates the child's whole process
// tree — including grandchildren such as lock holders — then waits for the
// tree to be reaped before scratch removal. `detached` creates the group on
// POSIX; on win32 `taskkill /t` is the process-tree terminate operation.
function forkOptions(environment) {
  return {
    env: environment,
    stdio: ["ignore", "ignore", "inherit", "ipc"],
    detached: process.platform !== "win32",
  };
}

function killTree(child, signal) {
  if (process.platform === "win32") {
    if (child.pid !== undefined) {
      spawnSync("taskkill", ["/pid", String(child.pid), "/t", "/f"], { stdio: "ignore" });
    }
    return;
  }
  try {
    process.kill(-child.pid, signal);
    return;
  } catch {
    // The group is gone or never formed; fall back to the direct child.
  }
  try {
    child.kill(signal);
  } catch {
    // Already exited.
  }
}

function withDeadline(wait, ms, label) {
  let timer;
  const timeout = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(`${label} did not arrive within ${ms}ms`)), ms);
  });
  return Promise.race([wait, timeout]).finally(() => clearTimeout(timer));
}

function childExited(child) {
  return child.exitCode !== null || child.signalCode !== null;
}

function processGroupExists(pid) {
  if (process.platform === "win32" || pid === undefined) return false;
  try {
    process.kill(-pid, 0);
    return true;
  } catch (error) {
    return error?.code === "EPERM";
  }
}

function pause(ms) {
  return new Promise((resolve) => {
    setTimeout(resolve, ms);
  });
}

async function waitForTree(child, wait, ms) {
  let waitSettled = false;
  const exited = Promise.resolve(wait).then(
    () => {
      waitSettled = true;
    },
    () => {
      waitSettled = true;
    },
  );
  const expiresAt = Date.now() + ms;
  while (!childExited(child) || processGroupExists(child.pid)) {
    const remaining = expiresAt - Date.now();
    if (remaining <= 0) return false;
    const interval = pause(Math.min(25, remaining));
    if (!childExited(child) && !waitSettled) await Promise.race([exited, interval]);
    else await interval;
  }
  return true;
}

async function terminateTree(child, exited, graceMs = 5_000) {
  if (!child) return;
  const wait = exited ?? once(child, "exit");
  if (!childExited(child) || processGroupExists(child.pid) || process.platform === "win32") {
    killTree(child, "SIGTERM");
  }
  if (await waitForTree(child, wait, graceMs)) return;
  killTree(child, "SIGKILL");
  if (!(await waitForTree(child, wait, graceMs))) {
    throw new Error("child process tree did not terminate within the forced termination deadline");
  }
}

module.exports = { forkOptions, terminateTree, withDeadline };
