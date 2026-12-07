import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  class Queries {
    static label;
    static {
      client.release();
    }
    static result = pool.query("select 1");
    later = pool.query("select 2");
  }
  void Queries;
  return pool.query("select 3");
}
