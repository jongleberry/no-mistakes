import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

async function enqueue(q) {
  await q.add("publish", {});
}

async function run(fn, q) {
  await fn(q);
}

async function mid(fn, q) {
  await run(fn, q);
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await mid(enqueue, queue);
  } finally {
    client.release();
  }
}
