import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(a) {
  outer: for (;;) {
    middle: for (;;) {
      for (let i = 0; i < 1; await pool.query("select 1")) {
        const client = await pool.connect();
        if (a) continue outer;
        continue middle;
      }
    }
  }
}
