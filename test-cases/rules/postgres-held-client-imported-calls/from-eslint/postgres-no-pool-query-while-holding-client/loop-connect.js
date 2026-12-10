import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrders(jobs) {
  for (const job of jobs) {
    const client = await pool.connect();
    await client.query("select 1");
    void job;
  }
}
