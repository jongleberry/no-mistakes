import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const holder = {
  get label() {
    return "primary";
  },
  pool,
};

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await holder.pool.query("select 1");
  } finally {
    client.release();
  }
}
