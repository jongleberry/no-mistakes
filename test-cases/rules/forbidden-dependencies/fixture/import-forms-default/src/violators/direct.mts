import { spawn, type ChildProcess } from "node:child_process";
import { Worker } from "worker_threads";
import "../missing/blocked-dir/direct";

export async function runDirect(): Promise<[typeof spawn, typeof Worker, ChildProcess | null]> {
  const fsMod = require("node:fs/promises");
  const timerMod = await import("timers/promises");
  void [fsMod, timerMod];
  return [spawn, Worker, null];
}
