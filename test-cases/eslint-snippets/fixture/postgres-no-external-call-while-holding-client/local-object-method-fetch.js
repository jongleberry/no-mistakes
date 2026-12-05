import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

const publish = {
  async send(url) {
    await fetch(url);
  },
};

export async function publishOrder(url) {
  const client = await pool.connect();
  try {
    await publish.send(url);
  } finally {
    client.release();
  }
}
