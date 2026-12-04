import { Pool } from "pg";
import { invoke } from "./invoke";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await invoke(async () => {
      await fetch("https://example.invalid/orders/" + id);
    });
  } finally {
    client.release();
  }
}
