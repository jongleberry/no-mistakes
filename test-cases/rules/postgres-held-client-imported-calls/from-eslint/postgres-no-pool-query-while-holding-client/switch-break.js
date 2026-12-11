import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id, flag, kind) {
  const client = await pool.connect();
  switch (kind) {
    case "a":
      if (flag) break;
      else return id;
    default:
      return id;
  }
  try {
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
