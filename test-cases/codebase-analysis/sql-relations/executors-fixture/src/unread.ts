import { query } from "@example/db";

declare function buildSql(): string;

export async function runUnread(
  dynamicSql: string,
  id: string,
  tableName: string,
  clause: string,
  flag: boolean,
) {
  await query(dynamicSql);
  await query(buildSql());
  await query(`SELECT id FROM items WHERE id = ${id}`);
  await query(`SELECT id FROM ${tableName}`);
  await query("SELECT id FROM orders " + clause);
  await query();
  let mutableSql = "SELECT id FROM accounts";
  mutableSql = dynamicSql;
  await query(mutableSql);
  const mixed = flag ? "SELECT id FROM items" : dynamicSql;
  await query(mixed);
}
