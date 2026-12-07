import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  try {
    outer: {
      do {
        break outer;
      } while (false);
      await pool.query("select 1");
    }
  } finally {
    client.release();
  }
}
