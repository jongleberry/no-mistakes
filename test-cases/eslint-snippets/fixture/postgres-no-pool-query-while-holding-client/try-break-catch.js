import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  switch (0) {
    case 0:
      try {
        break;
      } catch {
        return client;
      }
  }
  return pool.query("select 1");
}
