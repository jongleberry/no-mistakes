import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(flag) {
  const client = await pool.connect();
  do {
    try {
      break;
    } finally {
      flag;
    }
  } while (flag);
  return pool.query("select 1");
}
