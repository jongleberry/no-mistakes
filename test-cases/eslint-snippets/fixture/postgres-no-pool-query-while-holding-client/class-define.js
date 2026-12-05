import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

class Base {}

export async function loadOrder() {
  const client = await pool.connect();
  class Queries extends (pool.query("select 1"), Base) {
    [pool.query("select 2")]() {
      return pool.query("select 3");
    }
  }
  void Queries;
  client.release();
}
