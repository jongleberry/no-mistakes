import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

const runner = {
  async run() {
    return await pool.query("select 1");
  },
};

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await runner.run();
  } finally {
    client.release();
  }
}
