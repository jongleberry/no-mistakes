import { Pool } from "pg";

function makePool(host) {
  const p = new Pool({ host });
  return p;
}

const orders = makePool("orders.example.invalid");
const audit = makePool("audit.example.invalid");

export async function loadOrder(id) {
  const client = await orders.connect();
  try {
    return await audit.query("insert into audit(order_id) values ($1)", [id]);
  } finally {
    client.release();
  }
}
