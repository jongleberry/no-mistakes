import { Metrics } from "@example/metrics";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const metrics = new Metrics();

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await metrics.flush(id);
  } finally {
    client.release();
  }
}
