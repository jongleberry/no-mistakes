import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function connectInsideIfAndTryQuiet(flag, id) {
  if (flag) {
    const client = await pool.connect();
    await pool.query("select id from orders where id = $1", [id]);
    client.release();
  }
  try {
    const client = await pool.connect();
    await pool.query("select id from orders where id = $1", [id]);
    client.release();
  } finally {
    // non-transaction checkouts remain behind if/try barriers even with transactionHelpers set
  }
}
