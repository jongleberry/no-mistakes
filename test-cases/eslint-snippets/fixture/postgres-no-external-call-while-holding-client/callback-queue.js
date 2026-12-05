import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

async function enqueue(q) {
  await q.add("publish", {});
}

async function run(fn, q) {
  await fn(q);
  await fn(q);
  await fn(q || queue);
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await run(enqueue, queue);
  } finally {
    client.release();
  }
}
