import { Pool } from "pg";

const primary = new Pool({ host: "primary.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

function validate() {}

export async function loadOrder() {
  const client = await primary.connect();
  let db = primary;
  try {
    validate();
    db = await audit.connect();
    await db.query("select 1");
  } finally {
    await db.query("select 1");
    db?.release?.();
    client.release();
  }
}
