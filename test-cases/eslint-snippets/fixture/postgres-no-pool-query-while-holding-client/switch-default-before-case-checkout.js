import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(x) {
  let client;
  switch (x) {
    default:
      await pool.query("select 1");
      break;
    case ((client = await pool.connect()), 0):
      break;
  }
  return client;
}
