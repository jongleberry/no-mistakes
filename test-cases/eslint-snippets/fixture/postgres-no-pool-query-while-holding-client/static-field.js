import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  class Queries {
    static result = pool.query("select 1");
  }
  const Built = class {
    static result = pool.query("select 1");
  };
  void Queries;
  void Built;
  client.release();
}

export async function block() {
  const client = await pool.connect();
  class Queries {
    static {
      pool.query("select 1");
    }
  }
  void Queries;
  client.release();
}
