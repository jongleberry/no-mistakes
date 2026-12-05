import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await (async (q) => {
      await q.add("publish", { id });
    })(queue);
  } finally {
    client.release();
  }
}
