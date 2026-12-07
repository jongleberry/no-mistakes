import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(service) {
  const client = await pool.connect();
  try {
    return await service.query.call(pool, "select 1");
  } finally {
    client.release();
  }
}
