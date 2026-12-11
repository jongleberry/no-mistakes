import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    await queue.add("publish", { id });
  } finally {
    client.release();
  }
}
