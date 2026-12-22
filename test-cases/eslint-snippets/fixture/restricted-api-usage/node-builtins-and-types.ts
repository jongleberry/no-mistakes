import { execSync } from "node:child_process";
import { spawn } from "child_process";
import { readFile } from "node:fs/promises";
import { writeFile } from "fs/promises";
import { test as nodeOnlyTest } from "node:test";
import { test as npmTestPkg } from "test";

import type { paginateItems } from "@example/sdk";
import { type paginateUsers, fetchItem } from "@example/sdk";
import type defaultSdk from "@example/sdk";
import type { ChildProcess } from "node:child_process";
import type * as typedRunner from "@example/test-runner";
import type typedEq = require("@example/test-runner");

export { execFile } from "node:child_process";
export { fork } from "child_process";
export * from "node:fs/promises";
export * as bareFsPromises from "fs/promises";

export type { paginateItems as ExportedPaginateType } from "@example/sdk";
export { type paginateUsers as InlinePaginateType, fetchItem as safeExport } from "@example/sdk";
export type * from "@example/sdk";
export type * as sdkTypeNs from "@example/sdk";
export type { ChildProcess as ReexportedChildProcess } from "node:child_process";

export async function loadRuntimeModules() {
  const cjsPrefixed = require("node:child_process");
  const cjsBare = require("child_process");
  const dynPrefixed = await import("node:fs/promises");
  const dynBare = await import("fs/promises");
  return [
    execSync,
    spawn,
    readFile,
    writeFile,
    nodeOnlyTest,
    npmTestPkg,
    fetchItem,
    cjsPrefixed,
    cjsBare,
    dynPrefixed,
    dynBare,
  ];
}

type DynamicKey = string;
export type BadQualified = typedRunner.test;
export type BadQuery = typeof typedRunner.mergeTests;
export type BadIndexed = (typeof typedRunner)["default"];
export type UnknownIndexed = (typeof typedRunner)[DynamicKey];
export type WholeNamespaceType = typeof typedRunner;
export type { typedRunner };
export type BadEqMember = typedEq.test;
export type AllowedQualified = typedRunner.Page;
export type AllowedEqMember = typedEq.Page;
export type SdkDefaultType = typeof defaultSdk;
export type ChildProcRef = ChildProcess;
