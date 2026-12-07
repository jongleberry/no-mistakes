import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function loadHeldLines(id) {
  return id;
}

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    return await loadHeldLines(id);
  } finally {
    client.release();
  }
}
