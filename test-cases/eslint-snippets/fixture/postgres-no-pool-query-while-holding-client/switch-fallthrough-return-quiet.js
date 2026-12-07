import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(x, work) {
  const client = await pool.connect();
  try {
    switch (x) {
      case 0:
        work();
      default:
        return client;
    }
    return await pool.query("select 1");
  } finally {
    client.release();
  }
}
