import { publish } from "@example/metrics";
import { pool } from "./db";

export async function publishAll(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => publish(id)));
  } finally {
    client.release();
  }
}
