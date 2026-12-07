import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(k) {
  let client;
  done: {
    try {
      switch (k) {
        case "a":
          client = await pool.connect();
          break done;
        default:
          break done;
      }
    } finally {
      await pool.query("select 1");
      client?.release();
    }
  }
}
