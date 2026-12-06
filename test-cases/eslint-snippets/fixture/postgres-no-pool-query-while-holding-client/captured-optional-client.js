import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

let listener;

export async function setup() {
  listener = await pool.connect();
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    await listener?.query("select 1");
  } finally {
    client.release();
  }
}
