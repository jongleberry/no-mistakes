export async function loadRuntimeForms() {
  const cp = require("node:child_process");
  const wt = require("worker_threads");
  const resolvedMissing = require.resolve("../missing/listener");
  const dynFs = await import("node:fs/promises");
  const dynTimers = await import("timers/promises");
  const dynMissing = await import("../missing/blocked-dir/dynamic");
  return [cp, wt, resolvedMissing, dynFs, dynTimers, dynMissing];
}
