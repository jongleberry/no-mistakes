import { read } from "@example/db";
import { TARGETS } from "./targets.mts";

export function loadTarget(name: string) {
  const row = TARGETS.find((t) => t.name === name);
  if (!row) return;
  return read(`SELECT ${row.column} FROM ${row.table} ORDER BY id DESC LIMIT 1`);
}
