import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(flag, url) {
  const client = await pool.connect();
  async function publish() {
    if (flag) client.release();
    await fetch(url);
  }
  try {
    await publish();
  } finally {
    if (!flag) client.release();
  }
}
