import type { ChildProcess } from "node:child_process";
import { type Worker } from "worker_threads";
import type { SecretConfig } from "../secret/blocked.mts";
import type { WsShape } from "@acme/forbidden-ws";

export type { ChildProcess as ReexportedChild } from "node:child_process";
export type * from "../missing/listener";
export type DynamicTimer = import("timers/promises").TimerOptions;

export type ForbiddenTypeBundle = [ChildProcess, Worker, SecretConfig, WsShape, DynamicTimer];
