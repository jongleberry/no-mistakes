import { test as nodeRunner } from "node:test";
import type { FetchOptions } from "@example/sdk";
import { type ItemRecord, fetchItem } from "@example/sdk";
import type { ParsedPath } from "node:path";
import type { TestContext } from "node:test";
import type * as typedRunner from "@example/test-runner";
import type typedEq = require("@example/test-runner");
import type * as unrestrictedTypes from "@example/unrestricted";

export { test as reexportedNodeRunner } from "node:test";
export type { FetchOptions } from "@example/sdk";
export { type ItemRecord as PublicRecord } from "@example/sdk";
export type { ParsedPath } from "node:path";
export type * from "@example/unrestricted";
export type { unrestrictedTypes };

type DynamicKey = string;
export type AllowedQualified = typedRunner.Page;
export type AllowedQuery = typeof typedRunner.expect;
export type AllowedIndexed = (typeof typedRunner)["Page"];
export type UnknownIndexed = (typeof typedRunner)[DynamicKey];
export type AllowedEq = typedEq.Locator;
export type UnrestrictedAll = typeof unrestrictedTypes;

export async function runClean(record: ItemRecord, options: FetchOptions, ctx: TestContext) {
  const cjsNodeTest = require("node:test");
  const dynNodeTest = await import("node:test");
  return [fetchItem(), nodeRunner, cjsNodeTest, dynNodeTest, record, options, ctx];
}
