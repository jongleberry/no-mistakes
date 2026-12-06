import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function releaseAndFetch(client, url) {
  client.release();
  await fetch(url);
}

export async function run() {
  const client = await pool.connect();
  await releaseAndFetch(client, "https://example.invalid/after");
}
