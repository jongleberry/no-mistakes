import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

let pending;

async function waitForPending() {
  await pending;
}

export async function run() {
  const client = await pool.connect();
  try {
    pending = fetch("https://example.invalid/earlier-helper");
    await waitForPending();
  } finally {
    client.release();
  }
}
