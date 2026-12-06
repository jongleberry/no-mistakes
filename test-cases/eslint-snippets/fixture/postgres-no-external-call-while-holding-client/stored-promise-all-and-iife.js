import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function run() {
  const client = await pool.connect();
  try {
    const pending = Promise.all([fetch("https://example.invalid/all").then((res) => res.json())]);
    await pending;
    await (() => fetch("https://example.invalid/iife-return"))();
  } finally {
    client.release();
  }
}
