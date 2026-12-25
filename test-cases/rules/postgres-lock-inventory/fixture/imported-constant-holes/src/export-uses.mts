import { query, sql } from "@example/db";
import { LOCK_ALIAS, LOCK_BUILT, LOCAL_SIZE } from "./export-forms.mts";
import DEFAULT_FRAGMENT from "./default-fragment.mts";
import DEFAULT_SIZE from "./default-plain.mts";

// The aliased, builder-built and default-exported fragments stay unresolved
// rather than binding silently; the plain twins still bind.
export async function exportForms(owner: string) {
  await query(sql`SELECT id FROM members WHERE ${LOCK_ALIAS}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${LOCK_BUILT}`); // GAP
  await query(sql`SELECT id FROM members WHERE ${DEFAULT_FRAGMENT}`); // GAP
  await query(sql`SELECT id FROM members LIMIT ${LOCAL_SIZE} OFFSET 0`);
  await query(sql`SELECT id FROM members LIMIT ${DEFAULT_SIZE} OFFSET 0`);
}
