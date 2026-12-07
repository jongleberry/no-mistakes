import { Pool } from "pg";

const primary = new Pool({ host: "primary.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

export async function loadOrder() {
  const mainClient = await primary.connect();
  let db;
  try {
    try {
      db = await audit.connect();
      await db.query("select 1");
      db.release();
      db = primary;
    } finally {
      await db?.query("select 1");
    }
  } finally {
    mainClient.release();
  }
}
