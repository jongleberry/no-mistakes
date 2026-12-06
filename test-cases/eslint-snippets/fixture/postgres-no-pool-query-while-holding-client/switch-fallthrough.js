import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(kind) {
  const client = await pool.connect();
  switch (kind) {
    case "a":
      client.release();
    case "b":
      await pool.query("select 1");
      break;
    default:
      client.release();
  }
}
