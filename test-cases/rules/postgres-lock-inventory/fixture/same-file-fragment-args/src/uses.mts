import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered, memberFiltered } from "./helpers.mts";
import {
  ACTIVE_LOCKED,
  filter as DESTRUCTURED_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "./fragments.mts";

declare const on: boolean;

function here({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

export async function forms(...args: { filter: SQLStatement }[]) {
  await query(here(on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED })); // LOCK
  await query(here(on ? { filter: PLAIN_TAIL } : { filter: PLAIN_TAIL }));
  await query(here(on ? { filter: ACTIVE_LOCKED } : { filter: args[0].filter })); // GAP
  await query(here(...args)); // GAP
  await query(filtered(on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED })); // GAP
  await query(memberFiltered({ filter: DESTRUCTURED_LOCKED })); // GAP
}
