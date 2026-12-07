import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(url) {
  const client = await pool.connect();
  async function publish() {
    client.release();
    await fetch(url);
  }
  await publish();
}
