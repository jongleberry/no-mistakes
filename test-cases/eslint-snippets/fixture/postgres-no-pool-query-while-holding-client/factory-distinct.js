import { Pool } from "pg";

function createPool(host) {
  return new Pool({ host });
}

const orders = createPool("orders.example.invalid");
const audit = createPool("audit.example.invalid");

export async function loadOrder(id) {
  const client = await orders.connect();
  try {
    return await audit.query("insert into audit(order_id) values ($1)", [id]);
  } finally {
    client.release();
  }
}
