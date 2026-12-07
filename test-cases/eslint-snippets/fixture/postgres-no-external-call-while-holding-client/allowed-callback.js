import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

async function run(fn) {
  await fn();
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await run(queue);
  } finally {
    client.release();
  }
}
