import { Pool, type PoolClient } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function releaseAndFetch(this: void, client: PoolClient, url: string) {
  client.release();
  await fetch(url);
}

export async function run() {
  const client = await pool.connect();
  await releaseAndFetch(client, "https://example.invalid/ts-this-released");
}
