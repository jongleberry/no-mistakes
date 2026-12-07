import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const borrow = () => pool.connect();

export async function loadOrder() {
  const client = await borrow();
  try {
    return await pool.query("select 1");
  } finally {
    client.release();
  }
}
