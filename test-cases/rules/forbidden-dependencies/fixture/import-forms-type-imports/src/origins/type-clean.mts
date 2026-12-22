import type { ParsedPath } from "node:path";
import { type FormatInputPathObject } from "path";
import type { PublicRecord } from "../public/allowed.mts";
import type { TestContext } from "node:test";

export type { HelperShape } from "../missing/allowed-helper";
export type * from "../missing/allowed-dir/types";
export type DynamicPath = import("node:path").ParsedPath;

export function checkCleanTypes(
  parsed: ParsedPath | null,
  fmt: FormatInputPathObject | null,
  rec: PublicRecord | null,
  ctx: TestContext | null,
) {
  return [parsed, fmt, rec, ctx];
}
