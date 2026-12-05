import { Pool } from "pg";

function makePool(host) {
  return new Pool({ host });
}

export async function loadOrder(id) {
  const client = await makePool("orders.example.invalid").connect();
  try {
    return await makePool("audit.example.invalid").query(
      "insert into audit(order_id) values ($1)",
      [id],
    );
  } finally {
    client.release();
  }
}
