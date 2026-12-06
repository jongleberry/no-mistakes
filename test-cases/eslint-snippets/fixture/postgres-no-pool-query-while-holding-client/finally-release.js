import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    client.release();
  } finally {
    pool.idleCount;
  }
  return pool.query("select id from orders where id = $1", [id]);
}

export async function abandoned() {
  try {
    const client = await pool.connect();
    throw new Error(client.escapeLiteral("x"));
  } finally {
    return null;
  }
}
