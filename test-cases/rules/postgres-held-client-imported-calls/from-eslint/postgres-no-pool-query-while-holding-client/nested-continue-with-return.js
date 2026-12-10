import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(a, b) {
  let client;
  for (let i = 0; i < 1; await pool.query("select 1")) {
    if (a) {
      if (b) {
        client = await pool.connect();
        continue;
      }
      return i;
    } else {
      continue;
    }
  }
  return client;
}
