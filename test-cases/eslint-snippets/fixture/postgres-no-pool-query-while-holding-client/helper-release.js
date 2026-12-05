import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  const done = () => client.release();
  done();
  return pool.query("select 1");
}

export async function loadBlock() {
  const client = await pool.connect();
  function done() {
    client.release();
  }
  done();
  return pool.query("select 1");
}
