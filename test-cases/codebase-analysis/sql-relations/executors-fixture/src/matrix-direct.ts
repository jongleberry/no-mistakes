import { query, read, runCustom, write } from "@example/db";

export async function runMatrixDirect(dynamicSql: string) {
  await query("SELECT id FROM direct_query_items");
  await read("SELECT id FROM direct_read_orders");
  await write("INSERT INTO direct_write_accounts (id) VALUES ($1)", [1]);
  await write(dynamicSql);
  await runCustom("SELECT id FROM direct_custom_events");
}

export async function runMatrixDirectShadowed(
  query: (sql: string) => Promise<void>,
  read: (sql: string) => Promise<void>,
  write: (sql: string) => Promise<void>,
  runCustom: (sql: string) => Promise<void>,
  dynamicSql: string,
) {
  await query("SELECT id FROM ghost_shadow_query");
  await read("SELECT id FROM ghost_shadow_read");
  await write(dynamicSql);
  await runCustom("SELECT id FROM ghost_shadow_custom");
}
