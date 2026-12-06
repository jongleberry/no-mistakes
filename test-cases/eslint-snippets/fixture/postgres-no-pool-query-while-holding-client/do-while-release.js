import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  do {
    client.release();
  } while (false);
  return pool.query("select id from orders where id = $1", [id]);
}

export function finished(client) {
  do {
    return client;
  } while (false);
}
