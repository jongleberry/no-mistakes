import { Pool } from "pg";
import { courier, makeCache, makePreview, preview } from "./clients";

const pool = new Pool();
export async function loadOrder(key: string) {
  const client = await pool.connect();
  try {
    const cache = makeCache();
    const draft = makePreview();
    await cache.get(key);
    await draft.get(key);
    await courier.send(key);
    await preview.send(key);
  } finally {
    client.release();
  }
}
