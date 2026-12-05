import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(stop, sql) {
  do {
    if (stop) break;
    else {
      const client = await pool.connect();
      continue;
    }
  } while ((await pool.query(sql), false));
}

export async function throughFinally(stop, sql) {
  do {
    try {
      if (stop) break;
      else {
        const client = await pool.connect();
        continue;
      }
    } finally {
      stop;
    }
  } while ((await pool.query(sql), false));
}
