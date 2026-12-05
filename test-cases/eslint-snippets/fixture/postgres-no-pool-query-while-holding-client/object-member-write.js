import { Pool } from "pg";

const orders = new Pool({ host: "orders.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

export async function loadOrder() {
  const holder = { pool: orders };
  holder.pool = audit;
  const client = await holder.pool.connect();
  try {
    return await audit.query("select 1");
  } finally {
    client.release();
  }
}
