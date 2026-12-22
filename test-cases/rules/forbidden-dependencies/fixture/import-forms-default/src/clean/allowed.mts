import { join } from "node:path";
import { resolve } from "path";
import { runTest } from "test";
import { openDb } from "sqlite";
import "../missing/allowed-helper";
import type { ChildProcess } from "node:child_process";
import { type Worker } from "worker_threads";
import type { SecretConfig } from "../secret/blocked.mts";
import type { WsShape } from "@acme/forbidden-ws";

export { basename } from "node:path";
export * from "path";
export * from "../missing/allowed-helper";
export * from "../missing/exempt-listener";
export type { ChildProcess as ReexportedChild } from "node:child_process";
export type * from "../missing/listener";

export async function runClean(
  proc: ChildProcess | null,
  worker: Worker | null,
  secret: SecretConfig | null,
  ws: WsShape | null,
) {
  const cjsPath = require("node:path");
  const cjsBarePath = require("path");
  const cjsTestPkg = require("test");
  const cjsAllowedMissing = require("../missing/allowed-helper");
  const dynPath = await import("node:path");
  const dynTestPkg = await import("test");
  const dynAllowedMissing = await import("../missing/allowed-helper");
  return [
    join("a", "b"),
    resolve("c"),
    runTest,
    openDb,
    proc,
    worker,
    secret,
    ws,
    cjsPath,
    cjsBarePath,
    cjsTestPkg,
    cjsAllowedMissing,
    dynPath,
    dynTestPkg,
    dynAllowedMissing,
  ];
}
