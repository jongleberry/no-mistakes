import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

const repo = {
  async *query() {
    yield await pool.query("select 1");
  },
};

export async function loadOrder() {
  const client = await pool.connect();
  let iter;
  try {
    iter = repo.query();
  } finally {
    client.release();
  }
  return iter.next();
}
