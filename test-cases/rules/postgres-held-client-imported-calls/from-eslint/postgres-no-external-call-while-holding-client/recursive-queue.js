import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

async function send(q) {
  await q.add("publish", {});
}

async function relay(q, go) {
  await send(q);
  await send(q);
  if (go) await relay(q, false);
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await relay(queue, true);
  } finally {
    client.release();
  }
}
