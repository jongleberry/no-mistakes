import { Pool } from "pg";

const orders = new Pool({ host: "orders.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

function getAuditPool(flag) {
  try {
    return audit;
  } finally {
    if (flag) return audit;
  }
}

export async function loadOrder(flag) {
  const client = await orders.connect();
  try {
    return await getAuditPool(flag).query("select 1");
  } finally {
    client.release();
  }
}
