import { Pool } from "pg";

const primary = new Pool({ host: "primary.example.invalid" });
const replica = new Pool({ host: "replica.example.invalid" });

function borrow(this: void, db: Pool, backup: Pool) {
  return db.connect();
}

export async function loadOrder() {
  const client = await borrow(primary, replica);
  try {
    await replica.query("select 1");
    return await primary.query("select 1");
  } finally {
    client.release();
  }
}
