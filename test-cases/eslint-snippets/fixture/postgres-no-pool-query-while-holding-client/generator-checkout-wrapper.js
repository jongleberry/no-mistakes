import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function* borrow(db) {
  return db.connect();
}

export async function loadOrder() {
  const iterator = borrow(pool);
  await pool.query("select 1");
  return iterator.next();
}
