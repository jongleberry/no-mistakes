import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function start(connection) {
  await connection.connect();
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await start(pool);
  } finally {
    client.release();
  }
}
