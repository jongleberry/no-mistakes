import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function mid(callback) {
  await callback();
}

async function outer(id) {
  await mid(async () => {
    await fetch("https://example.invalid/orders/" + id);
  });
}

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await outer(id);
  } finally {
    client.release();
  }
}
