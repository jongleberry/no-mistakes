import type { ChildProcess } from "node:child_process";
import { type Worker, publicFlag } from "worker_threads";
import type { BlockedRecord } from "../secret/blocked.mts";
import type { WsSecret } from "@acme/forbidden-ws";

export type { Listener } from "../missing/listener";
export type * from "../missing/blocked-dir/types";
export type DynamicTimer = import("timers/promises").TimerOptions;

export function checkTypes(
  proc: ChildProcess | null,
  worker: Worker | null,
  record: BlockedRecord | null,
  secret: WsSecret | null,
) {
  return [publicFlag, proc, worker, record, secret];
}
