import { query, sql } from "@example/db";
import { LOCK_ALIAS, LOCK_BUILT, LOCAL_SIZE, PLAIN_WRAP, LOCKS, LOCK_LIST, LOCK_COND, LOCK_NULLISH, LOCK_OR, LOCK_AND, LOCK_PICKED, PLAIN_SIZE, MIXED_SIZE } from "./export-forms.mts";
import DEFAULT_FRAGMENT from "./default-fragment.mts";
import DEFAULT_SIZE from "./default-plain.mts";
import DEFAULT_BUILT from "./default-built.mts";
import DEFAULT_MEMBER from "./default-member.mts";

// Aliased, builder-built, wrapped and default-exported fragments stay
// unresolved rather than binding silently; the plain twins still bind.
export async function exportForms(owner: string) {
  await query(sql`SELECT id FROM members WHERE ${LOCK_ALIAS}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${LOCK_BUILT}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${DEFAULT_FRAGMENT}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${LOCKS}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${LOCK_LIST}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${LOCK_COND}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${DEFAULT_BUILT}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${DEFAULT_MEMBER}`); // GAP
  await query(sql`SELECT id FROM members LIMIT ${LOCAL_SIZE} OFFSET 0`);
  await query(sql`SELECT id FROM members LIMIT ${DEFAULT_SIZE} OFFSET 0`);
  await query(sql`SELECT id FROM members WHERE ${LOCK_NULLISH}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${LOCK_OR}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${LOCK_AND}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${LOCK_PICKED}`); // GAP
  await query(sql`SELECT id FROM members LIMIT ${PLAIN_WRAP.size} OFFSET 0`);
  await query(sql`SELECT id FROM members LIMIT ${PLAIN_SIZE} OFFSET 0`);
  await query(sql`SELECT id FROM members LIMIT ${MIXED_SIZE} OFFSET 0`);
}

