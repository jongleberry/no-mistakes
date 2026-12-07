import { Pool } from "pg";

const orders = new Pool({ host: "orders.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

async function recordAudit(db, id) {
  return db.query("insert into audit(order_id) values ($1)", [id]);
}

export async function loadOrder(id) {
  const client = await orders.connect();
  try {
    return await recordAudit(audit, id);
  } finally {
    client.release();
  }
}
