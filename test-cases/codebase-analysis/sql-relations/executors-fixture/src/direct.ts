import { query, read, write } from "@example/db";

export async function runDirect(id: string, flag: boolean) {
  await query("SELECT id FROM items WHERE id = $1", [id]);
  await read(`
    SELECT id
    FROM orders
    JOIN accounts ON accounts.id = orders.account_id
  `);
  await write("UPDATE items SET status = 'done' WHERE id = $1", [id]);
  await query({ text: "DELETE FROM sessions WHERE expired = true" });
  const sqlText = "SELECT id FROM events";
  await query(sqlText);
  const branchSql = flag ? "SELECT id FROM items" : "SELECT id FROM orders";
  await query(branchSql);
  await query("SELECT id\nFROM audit_log");
  await query("SELECT extra.id FROM items");
  await query("GRANT SELECT ON items TO app_role");
  await query("SELECT id FROM items WHERE ");
  await query("");
}
