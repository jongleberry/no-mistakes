import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(kind) {
  const client = await pool.connect();
  outer: {
    try {
      switch (kind) {
        case "leave":
          break outer;
        default:
          break;
      }
    } finally {
      client.release();
    }
  }
  return pool.query("select 1");
}
