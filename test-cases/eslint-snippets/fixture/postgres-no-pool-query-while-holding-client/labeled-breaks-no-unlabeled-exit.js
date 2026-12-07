import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(a) {
  const client = await pool.connect();
  try {
    outer: {
      inner: {
        do {
          if (a) break outer;
          break inner;
        } while (false);
        await pool.query("select 1");
      }
    }
  } finally {
    client.release();
  }
}
