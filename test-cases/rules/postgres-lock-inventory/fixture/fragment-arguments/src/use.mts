import { query, sql } from "@example/db";
function local(options) { return sql`SELECT id FROM members ${options.lock}`; }
const options = { lock: sql`FOR UPDATE`, page: 1 };
const aliased = options;
const holder = { aliased };
export async function argumentsAndHolders() {
  await query(local(aliased)); // GAP
  await query(local(holder.aliased)); // GAP
}

import { choice, logical, inline, plain } from "./helpers.mts";
export async function branches() {
  await query(choice()); // GAP
  await query(logical()); // GAP
  await query(inline()); // GAP
  await query(plain()); // CLEAN
}

import { computed, array, sizes } from "./helpers.mts";
export async function containers() {
  await query(computed()); // GAP
  await query(array()); // GAP
  await query(sizes()); // CLEAN
}
