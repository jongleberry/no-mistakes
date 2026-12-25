import { Pool } from "pg";

export async function queryWhileHeld() {
  const db = getPool();
  const client = await db.connect();
  await getPool().query("select 1"); // same pool, from the getter below
  client.release();
}

export async function queryAfterRelease() {
  const db = getPool();
  const client = await db.connect();
  client.release();
  await getPool().query("select 1");
}

const shared = new Pool({ host: "example.invalid" });
const getPool = () => shared;
