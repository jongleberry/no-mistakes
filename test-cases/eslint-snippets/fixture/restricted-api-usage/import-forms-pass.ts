import * as runner from "@example/test-runner";
import * as unusedRunner from "@example/test-runner";
import * as unrestricted from "@example/unrestricted";
import { fetchItem } from "@example/sdk";
import { join as joinNode } from "node:path";
import { resolve as resolveBare } from "path";
import { test as pkgTest } from "test";
import { open as pkgSqlite } from "sqlite";
import processBrowser from "process/browser";
import punycodeSlash from "punycode/";
import type { paginateItems } from "@example/sdk";
import { type paginateUsers, listSafeItems } from "@example/sdk";
import type defaultSdk from "@example/sdk";
import type { execSync } from "node:child_process";
import type * as typedRunner from "@example/test-runner";
import type typedCjs = require("@example/sdk");

export { join } from "node:path";
export * from "path";
export * from "process/browser";
export * from "punycode/";
export { test as reexportedPkgTest } from "test";
export type { paginateItems as ReexportedType } from "@example/sdk";
export { type paginateUsers as InlineReexportedType, fetchItem as safeFetch } from "@example/sdk";
export type * from "@example/sdk";
export type * as sdkTypes from "@example/sdk";
export { unrestricted };

declare const timerId: number;
declare const timers: { clearInterval(id: number): void };
declare const page: { goto(url: string): Promise<string> };
declare class StandardWorker {}
declare function useNamespace(ns: unknown): void;

export async function runAllowedForms(value: unknown, currentPage: runner.Page) {
  runner.expect(value).toBe(1);
  (0, runner).expect(value).toBe(1);
  const { expect: check } = runner;
  check(value).toBe(1);
  let assignedCheck: unknown;
  ({ expect: assignedCheck } = runner);
  void assignedCheck;
  useNamespace(unrestricted);

  (0, clearInterval)(timerId);
  (0, timers.clearInterval)(timerId);
  (0, fetchItem)();
  (0, listSafeItems)();
  const keptGoto = await (0, page.goto)("/dashboard");
  new (0, StandardWorker)();

  const pathMod = require("node:path");
  const barePathMod = (0, require)("path");
  const testPkgMod = require("test");
  const processBrowserMod = require("process/browser");
  const punycodeSlashMod = require("punycode/");
  const dynamicPath = await import("node:path");
  const dynamicTestPkg = await import("test");
  const dynamicProcessBrowser = await import("process/browser");
  const dynamicPunycodeSlash = await import("punycode/");

  return [
    joinNode("a", "b"),
    resolveBare("c"),
    pkgTest,
    pkgSqlite,
    processBrowser,
    punycodeSlash,
    currentPage,
    keptGoto,
    pathMod,
    barePathMod,
    testPkgMod,
    processBrowserMod,
    punycodeSlashMod,
    dynamicPath,
    dynamicTestPkg,
    dynamicProcessBrowser,
    dynamicPunycodeSlash,
  ];
}

export function withShadowedBindings(
  paginateItems: () => void,
  require: (specifier: string) => unknown,
  runner: { test(): void },
) {
  (0, paginateItems)();
  (0, require)("@example/sdk");
  runner.test();
  useNamespace(runner);
}

export type ExpectType = typeof runner.expect;
export type IndexedPage = (typeof runner)["Page"];
export type TypedRunnerTest = typeof typedRunner.test;
export type TypedCjsMember = typedCjs.PaginateResult;
export type DefaultSdkShape = typeof defaultSdk;
export type ExecSyncType = typeof execSync;

export abstract class AllowedAccessorAndAbstractMethod {
  accessor runner = 1;
  abstract unusedRunner(): void;
}

export abstract class AllowedAbstractAccessorAndProperty {
  abstract accessor runner: number;
  abstract unusedRunner: string;
  abstract blockingWait: boolean;
}
