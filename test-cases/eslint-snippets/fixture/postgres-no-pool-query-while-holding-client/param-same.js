import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function getPool(source) {
  return source;
}

export async function loadOrder(id) {
  const client = await getPool(pool).connect();
  try {
    return await getPool(pool).query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
