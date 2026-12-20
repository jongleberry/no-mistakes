import { query } from "@example/db";
import { configure, dynamicSep } from "./mutate";

export const STATIC_BLOCK_ROOT = [{ table: "a_votes", column: "id" }];
class RunStatic {
  static {
    configure();
  }
}
const AFTER_STATIC_BLOCK = [
  ...STATIC_BLOCK_ROOT.map((c) => ({ table: c.table, column: c.column })),
];

export const NS_ROOT = [{ table: "a_votes", column: "id" }];
namespace InitNs {
  configure();
}
const AFTER_NS = [...NS_ROOT.map((c) => ({ table: c.table, column: c.column }))];

export const NS_FN_ROOT = [{ table: "a_votes", column: "id" }];
namespace DeferredNs {
  export function run() {
    configure();
  }
}
const AFTER_NS_FN = [
  ...NS_FN_ROOT.map((c) => ({ table: c.table, column: c.column })),
];

export const INSTANCE_ROOT = [{ table: "a_votes", column: "id" }];
class DeferredField {
  value = configure();
  accessor acc = configure();
}
const AFTER_INSTANCE = [
  ...INSTANCE_ROOT.map((c) => ({ table: c.table, column: c.column })),
];

export const STATIC_FIELD_ROOT = [{ table: "a_votes", column: "id" }];
class EagerField {
  static value = configure();
  static accessor acc = configure();
}
const AFTER_STATIC_FIELD = [
  ...STATIC_FIELD_ROOT.map((c) => ({ table: c.table, column: c.column })),
];

export const JOIN_ROOT = [{ table: "a_votes", column: "id" }];
const PURE_CSV = JOIN_ROOT.map((c) => c.table).join(",");
const AFTER_PURE_JOIN = [
  ...JOIN_ROOT.map((c) => ({ table: c.table, column: c.column })),
];

export const IMPURE_JOIN_ROOT = [{ table: "a_votes", column: "id" }];
const IMPURE_CSV = IMPURE_JOIN_ROOT.map((c) => c.table).join(dynamicSep());
{
  const IMPURE_JOIN_ROOT = [{ table: "a_votes" }];
  const SHADOWED_CSV = IMPURE_JOIN_ROOT.map((c) => c.table).join(",");
  void SHADOWED_CSV;
}
const AFTER_IMPURE_JOIN = [
  ...IMPURE_JOIN_ROOT.map((c) => ({ table: c.table, column: c.column })),
];

export const STALE_JOIN_ROOT = [{ table: "a_votes", column: "id" }];
configure();
export const AFTER_STALE_TARGET = [{ table: "a_votes", column: "id" }];
const STALE_CSV = STALE_JOIN_ROOT.map((c) => c.table).join(",");
const AFTER_STALE_JOIN = [
  ...AFTER_STALE_TARGET.map((c) => ({ table: c.table, column: c.column })),
];

export async function readStaticBlock(table: string) {
  console.log(RunStatic);
  const found = AFTER_STATIC_BLOCK.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}

export async function readNs(table: string) {
  console.log(InitNs);
  const found = AFTER_NS.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}

export async function readNsFn(table: string) {
  console.log(DeferredNs);
  const found = AFTER_NS_FN.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}

export async function readInstance(table: string) {
  console.log(DeferredField);
  const found = AFTER_INSTANCE.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}

export async function readStaticField(table: string) {
  console.log(EagerField);
  const found = AFTER_STATIC_FIELD.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}

export async function readPureJoin(table: string) {
  console.log(PURE_CSV);
  const found = AFTER_PURE_JOIN.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}

export async function readImpureJoin(table: string) {
  console.log(IMPURE_CSV);
  const found = AFTER_IMPURE_JOIN.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}

export async function readStaleJoin(table: string) {
  console.log(STALE_CSV);
  const found = AFTER_STALE_JOIN.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}
