import { join } from "node:path";
import type { ParsedPath } from "node:path";
import { resolve, type FormatInputPathObject } from "path";
import { runTest } from "test";
import type { TestContext } from "test";
import { openDb } from "sqlite";
import "../missing/allowed-helper";

export { basename } from "node:path";
export * from "path";
export * from "../missing/allowed-helper";
export * from "../missing/exempt-listener";
export type { HelperShape } from "../missing/allowed-helper";
export type * from "../missing/exempt-listener";

export async function runClean(
  parsed: ParsedPath | null,
  fmt: FormatInputPathObject | null,
  ctx: TestContext | null,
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
    parsed,
    fmt,
    ctx,
    cjsPath,
    cjsBarePath,
    cjsTestPkg,
    cjsAllowedMissing,
    dynPath,
    dynTestPkg,
    dynAllowedMissing,
  ];
}
