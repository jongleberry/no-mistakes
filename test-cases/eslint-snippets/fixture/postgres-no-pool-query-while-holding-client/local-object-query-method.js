import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

const repo = {
  query() {
    return pool.query("select 1");
  },
};

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await repo.query();
  } finally {
    client.release();
  }
}
