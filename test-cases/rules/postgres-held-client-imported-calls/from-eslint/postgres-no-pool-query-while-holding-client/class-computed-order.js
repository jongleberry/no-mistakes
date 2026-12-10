import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  class Box {
    static {
      client.release();
    }
    [(pool.query("select 1"), "method")]() {}
  }
  return Box;
}
