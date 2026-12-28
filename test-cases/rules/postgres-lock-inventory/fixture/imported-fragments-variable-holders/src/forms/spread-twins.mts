import { query, sql } from "@example/db";
import { filtered } from "../helpers.mts";
import { lockTail as activeFilter } from "../lock-tail.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

function here({ filter }: { filter: unknown }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

function plainFilter() {
  return PLAIN_TAIL;
}

export async function spreadArguments() {
  const locked = [{ filter: ACTIVE_LOCKED }] as const;
  const plain = [{ filter: PLAIN_TAIL }] as const;
  await query(here(...locked)); // GAP
  await query(here(...plain)); // GAP
  await query(filtered(...locked)); // GAP
  await query(filtered(...plain)); // GAP
}

export async function spreadFields(options: { filter?: unknown }) {
  await query(here({ filter: activeFilter(), ...options })); // GAP
  await query(here({ filter: plainFilter(), ...options }));
  await query(filtered({ filter: activeFilter(), ...options })); // GAP
  await query(filtered({ filter: plainFilter(), ...options })); // GAP
}
