import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function send(target) {
  await target();
}

export async function publishOrder(id, destination) {
  const client = await pool.connect();
  try {
    await send(destination);
  } finally {
    client.release();
  }
}
