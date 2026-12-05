import { Pool } from "pg";
import { formatOrder, loadLines } from "./order-lines";

const orders = new Pool({ host: "orders.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

export async function loadOrder(id) {
  const client = await orders.connect();
  try {
    await loadLines(audit, id);
    return await formatOrder(id);
  } finally {
    client.release();
  }
}
