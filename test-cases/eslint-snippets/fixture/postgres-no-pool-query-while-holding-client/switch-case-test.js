import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(sql) {
  const client = await pool.connect();
  switch (0) {
    case 0:
    case (client.release(), 1):
      await pool.query(sql);
      break;
  }
}
