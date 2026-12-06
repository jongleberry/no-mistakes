import { Pool } from "pg";
import { loadHeldLines } from "./order-lines";

const pool = new Pool({ host: "example.invalid" });

function load() {
  return loadHeldLines();
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await load();
  } finally {
    client.release();
  }
}
