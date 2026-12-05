import { Pool } from "pg";

const orders = new Pool({ host: "orders.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

function getPool(source) {
  return source;
}

export async function loadOrder(id) {
  const client = await getPool(orders).connect();
  try {
    return await getPool(audit).query("insert into audit(order_id) values ($1)", [id]);
  } finally {
    client.release();
  }
}
