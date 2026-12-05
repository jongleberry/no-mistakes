import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

export async function publishOrder(id, name) {
  const client = await pool.connect();
  try {
    await queue[name]("publish", { id });
  } finally {
    client.release();
  }
}
