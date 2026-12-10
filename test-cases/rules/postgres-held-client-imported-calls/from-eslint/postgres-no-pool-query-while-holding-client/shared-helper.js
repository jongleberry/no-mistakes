import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function getPool() {
  return pool;
}

export async function loadOrder(id) {
  const client = await getPool().connect();
  try {
    return await getPool().query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
