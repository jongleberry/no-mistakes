import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered, memberFiltered } from "./helpers.mts";
import { branchLock, ids, locking, scalarBranch, toId } from "./ids.mts";
import { v5 } from "uuid";
import {
  ACTIVE_LOCKED,
  defaulted as DEFAULTED_LOCKED,
  filter as DESTRUCTURED_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "./fragments.mts";

declare const on: boolean;
declare const x: string;

function here({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

function byId(id: unknown) {
  return sql`SELECT id FROM members WHERE id = ${id}`;
}

export async function forms(...args: { filter: SQLStatement }[]) {
  await query(here(on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED })); // LOCK
  await query(here(on ? { filter: PLAIN_TAIL } : { filter: PLAIN_TAIL }));
  await query(here(on ? { filter: ACTIVE_LOCKED } : { filter: args[0].filter })); // GAP
  await query(here(...args)); // GAP
  await query(filtered(on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED })); // LOCK
  await query(memberFiltered({ filter: DESTRUCTURED_LOCKED })); // GAP
  await query(memberFiltered({ filter: DEFAULTED_LOCKED })); // GAP
  await query(here({ filter: DEFAULTED_LOCKED })); // GAP
  await query(byId(toId(x)));
  await query(byId(ids.format(x)));
  await query(byId(v5(x, x)));
  await query(byId(scalarBranch(on, x)));
  await query(here({ filter: locking() })); // LOCK
  await query(here({ filter: branchLock(on) })); // GAP
  await query(byIdParts({ id: v5(x, x) }));
}

function byIdParts({ id }: { id: unknown }) {
  return sql`SELECT id FROM members WHERE id = ${id}`;
}
