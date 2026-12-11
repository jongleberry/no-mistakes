import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool();
const queue = new Queue("orders");

export async function publish() {
  const client = await pool.connect();
  await queue.add("publish", {});
  client.release();
}

export async function unrelated(queue) {
  const client = await pool.connect();
  await queue.add("publish", {});
  client.release();
}
