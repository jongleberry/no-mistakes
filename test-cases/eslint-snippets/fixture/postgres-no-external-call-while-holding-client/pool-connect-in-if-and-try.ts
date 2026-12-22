import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function connectInsideIfAndTryQuiet(flag: boolean, url: string) {
  if (flag) {
    const client = await pool.connect();
    await fetch(url);
    client.release();
  }
  try {
    const client = await pool.connect();
    await fetch(url);
    client.release();
  } finally {
    // non-transaction checkouts remain behind if/try barriers even with transaction options set
  }
}
