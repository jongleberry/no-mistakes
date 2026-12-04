import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function invoke(callback) {
  await callback();
}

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
