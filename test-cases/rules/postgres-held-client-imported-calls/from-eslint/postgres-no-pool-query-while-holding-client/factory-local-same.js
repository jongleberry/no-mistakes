import { Pool } from "pg";

function makePool(host) {
  const p = new Pool({ host });
  return p;
}

const orders = makePool("orders.example.invalid");

export async function loadOrder(id) {
  const client = await orders.connect();
  try {
    return await orders.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
