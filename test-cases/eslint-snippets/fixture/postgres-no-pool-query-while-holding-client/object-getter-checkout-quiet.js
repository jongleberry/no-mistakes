import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const ops = {
  get borrow() {
    return pool.connect();
  },
};

export async function loadOrder() {
  const client = await ops.borrow();
  try {
    return await pool.query("select 1");
  } finally {
    client.release();
  }
}
