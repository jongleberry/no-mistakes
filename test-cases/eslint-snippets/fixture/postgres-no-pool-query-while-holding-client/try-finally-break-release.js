import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function cleanup() {}

export async function loadOrder() {
  const client = await pool.connect();
  do {
    try {
      await client.query("select 1");
      client.release();
      break;
    } finally {
      cleanup();
    }
  } while (false);
  return pool.query("select 1");
}
