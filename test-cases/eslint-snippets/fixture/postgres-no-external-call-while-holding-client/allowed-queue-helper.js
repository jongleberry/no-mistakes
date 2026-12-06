import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

async function enqueue(id) {
  await queue.add("publish", { id });
}

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await enqueue(id);
  } finally {
    client.release();
  }
}
