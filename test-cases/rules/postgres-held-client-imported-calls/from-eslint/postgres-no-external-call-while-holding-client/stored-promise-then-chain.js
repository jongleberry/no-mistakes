import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function run() {
  const client = await pool.connect();
  try {
    const req = fetch("https://example.invalid/chain").then((res) => res.json());
    await req;
  } finally {
    client.release();
  }
}
