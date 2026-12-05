import { Pool } from "pg";

const orders = new Pool({ host: "orders.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

function second(x, p) {
  return p;
}

export async function loadOrder(id) {
  const client = await orders.connect();
  try {
    return await second(...[0, orders], audit).query("select 1 where $1", [id]);
  } finally {
    client.release();
  }
}
