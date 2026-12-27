import { query, sql } from "@example/db";
function local(options) { return sql`SELECT id FROM members ${options.lock}`; }
const options = { lock: sql`FOR UPDATE`, page: 1 };
const aliased = options;
const holder = { aliased };
export async function argumentsAndHolders() {
  await query(local(aliased)); // GAP
  await query(local(holder.aliased)); // GAP
}
