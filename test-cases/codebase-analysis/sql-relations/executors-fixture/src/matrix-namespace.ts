import * as db from "@example/db";
import * as otherDb from "@example/other";

export async function runMatrixNamespace(dynamicSql: string, key: string) {
  await db.query("SELECT id FROM ns_query_items");
  await db.read("SELECT id FROM ns_read_orders");
  await db.write("INSERT INTO ns_write_accounts (id) VALUES ($1)", [1]);
  await db.write(dynamicSql);
  await db.runCustom("SELECT id FROM ns_custom_events");
  await db["read"]("SELECT id FROM ns_bracket_read_shipments");
  await db[key]("SELECT id FROM ns_dyn_lit");
  await db[key](dynamicSql);

  const alias = db;
  await alias.read("SELECT id FROM ns_alias_read_invoices");
  await alias[key]("SELECT id FROM ns_alias_dyn");

  await otherDb.query("SELECT id FROM ghost_ns_query");
  await otherDb.read("SELECT id FROM ghost_ns_read");
  await otherDb.write("INSERT INTO ghost_ns_write (id) VALUES ($1)", [1]);
  await otherDb.write(dynamicSql);
  await otherDb.runCustom("SELECT id FROM ghost_ns_custom");
  await otherDb["read"]("SELECT id FROM ghost_ns_bracket_read");
  await otherDb[key]("SELECT id FROM ghost_ns_dyn_lit");
  await otherDb[key](dynamicSql);
}

export async function runMatrixNamespaceShadowed(
  db: Record<string, (sql: string) => Promise<void>>,
  key: string,
  dynamicSql: string,
) {
  await db.read("SELECT id FROM ghost_shadow_ns_read");
  await db[key](dynamicSql);
}
