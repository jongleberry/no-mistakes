import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(flag, kind) {
  const client = await pool.connect();
  outer: {
    if (flag) {
      switch (kind) {
        case "leave":
          break outer;
        default:
          break;
      }
      break outer;
    } else {
      break outer;
    }
    client.release();
  }
  return pool.query("select 1");
}
