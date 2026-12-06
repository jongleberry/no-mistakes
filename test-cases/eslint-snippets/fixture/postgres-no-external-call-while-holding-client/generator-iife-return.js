import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder() {
  const client = await pool.connect();
  try {
    return await (function* () {
      return fetch("https://example.invalid/status");
    })();
  } finally {
    client.release();
  }
}
