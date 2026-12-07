import type { Pool } from "pg";
import { auditPool } from "./db";

export async function loadAudit(db: Pool, id: string) {
  return db.query("select id from audit where order_id = $1", [id]);
}

export async function recordAudit(id: string) {
  return auditPool.query("insert into audit(order_id) values ($1)", [id]);
}
