import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id, destination) {
  const client = await pool.connect();
  try {
    await destination.push(id);
  } finally {
    client.release();
  }
}
