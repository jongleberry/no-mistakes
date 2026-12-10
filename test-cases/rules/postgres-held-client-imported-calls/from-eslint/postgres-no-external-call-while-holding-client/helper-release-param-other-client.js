import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const otherPool = new Pool({ host: "other.example.invalid" });

async function releaseAndFetch(client, url) {
  client.release();
  await fetch(url);
}

export async function run() {
  const first = await pool.connect();
  const second = await otherPool.connect();
  try {
    await releaseAndFetch(first, "https://example.invalid/while-second-held");
  } finally {
    second.release();
  }
}
