import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const { connect } = pool;
  const client = await connect.call(pool);
  try {
    return await pool.query("select 1");
  } finally {
    client.release();
  }
}
