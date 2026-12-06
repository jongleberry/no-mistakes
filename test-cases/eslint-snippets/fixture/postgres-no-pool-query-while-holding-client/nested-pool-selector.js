import { Pool } from "pg";

const orders = new Pool({ host: "orders.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

function second(_unused, pool) {
  return pool;
}

function choose(useOrders) {
  if (useOrders) return second(...[0], orders);
  return audit;
}

export async function loadOrder(useOrders) {
  const client = await orders.connect();
  try {
    return await choose(useOrders).query("select 1");
  } finally {
    client.release();
  }
}
