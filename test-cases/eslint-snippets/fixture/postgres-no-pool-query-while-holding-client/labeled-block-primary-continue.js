import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(flag, skip) {
  let client;
  for (; flag; await pool.query("select 1")) {
    block: {
      if (skip) break block;
      client = await pool.connect();
      continue;
    }
  }
  return client;
}
