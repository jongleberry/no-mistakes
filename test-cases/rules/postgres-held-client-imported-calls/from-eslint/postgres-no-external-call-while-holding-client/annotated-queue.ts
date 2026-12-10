import type { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string, queue: Queue) {
  const client = await pool.connect();
  try {
    await queue.add("publish", { id });
  } finally {
    client.release();
  }
}
