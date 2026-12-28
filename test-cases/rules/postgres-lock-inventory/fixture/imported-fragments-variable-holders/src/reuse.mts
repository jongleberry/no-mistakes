import { query, sql } from "@example/db";
import { filtered, memberFiltered } from "./helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "./spread-fragments.mts";
import { replace } from "./replace.mts";
import { lockTail as activeFilter } from "./lock-tail.mts";

export async function twice() {
  const options = { filter: PLAIN_TAIL };
  await query(filtered(options));
  await query(memberFiltered(options));
}

export async function logged() {
  const options = { filter: PLAIN_TAIL };
  console.log(options);
  await query(filtered(options));
}

export async function locked() {
  const options = { filter: ACTIVE_LOCKED };
  console.log(options);
  await query(filtered(options)); // LOCK
  await query(memberFiltered(options)); // LOCK
}

export async function changed() {
  const options = { filter: PLAIN_TAIL };
  await query(filtered(options));
  options.filter = ACTIVE_LOCKED;
  await query(memberFiltered(options)); // GAP
}

function list({ filter }: { filter: unknown }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

function count(options: { filter: unknown }) {
  return sql`SELECT count(*) FROM members WHERE ${options.filter}`;
}

export async function local() {
  const options = { filter: PLAIN_TAIL };
  await query(list(options));
  await query(count(options));
}

export async function shadow(console: { log(value: unknown): void }) {
  const options = { filter: PLAIN_TAIL };
  console.log(options);
  await query(filtered(options)); // GAP
}

export async function unknown(change: (value: unknown) => void) {
  const options = { filter: PLAIN_TAIL };
  change(options);
  await query(filtered(options)); // GAP
}

export async function importedWrite() {
  const options = { filter: PLAIN_TAIL };
  replace(options);
  await query(filtered(options)); // GAP
}

function withTail({ tail }: { tail: unknown }) {
  return sql`SELECT id FROM members WHERE ${tail}`;
}

export async function conditional(on: boolean, options: { filter?: unknown }) {
  const tail = ACTIVE_LOCKED;
  await query(withTail(on ? { tail } : { tail })); // LOCK
  await query(list({ filter: activeFilter(), ...options })); // GAP
}
