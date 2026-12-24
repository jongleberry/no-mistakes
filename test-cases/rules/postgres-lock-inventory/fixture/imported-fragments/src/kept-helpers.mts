import sql, { type SQLStatement } from "sql-template-strings";
import { log } from "@example/log";

export interface Find {
  id?: string;
  all: boolean;
}
export interface Filter {
  desc: boolean;
}

function fail(): never {
  throw new Error("id is required");
}
export function byIdOrFail({ id, all }: Find) {
  if (all) return sql`SELECT id FROM t`;
  return sql`SELECT id FROM t WHERE id = ${id ?? fail()} FOR UPDATE`;
}
export function byIdOrFailAlone(id: string | undefined, all: boolean) {
  if (all) return sql`SELECT id FROM t`;
  return sql`SELECT id FROM t WHERE id = ${id ?? fail()} FOR UPDATE`;
}
export function byIdOrNull({ id, all }: Find) {
  if (all) return sql`SELECT id FROM t`;
  return sql`SELECT id FROM t WHERE id = ${id ?? null} FOR UPDATE`;
}
export function byId({ id, all }: Find) {
  if (all) return sql`SELECT id FROM t`;
  return sql`SELECT id FROM t WHERE id = ${id ?? fail()}`;
}

// `log` is not in this repository, so what it does to `options` is unknown.
function order(options: Filter & { extra?: SQLStatement }) {
  return options.desc ? sql` ORDER BY id DESC` : sql` ORDER BY id`;
}
export function lockedList(options: Filter) {
  log(options);
  return sql`SELECT id FROM t`.append(order({ ...options, extra: sql`x` })).append(sql` FOR UPDATE`);
}
export function lockedListAlone(options: Filter) {
  log(options);
  return sql`SELECT id FROM t`.append(order({ ...options })).append(sql` FOR UPDATE`);
}
export function plainList(options: Filter) {
  log(options);
  return sql`SELECT id FROM t`.append(order({ ...options, extra: sql`x` }));
}

export function tailed({ tail }: { tail: SQLStatement }) {
  return sql`SELECT id FROM t`.append(tail);
}
