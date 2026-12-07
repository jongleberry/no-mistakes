import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function mark(id) {
  await fetch("https://example.invalid/orders/" + id);
}

async function run(target) {
  return await target.bind(null, "1");
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await run(mark);
  } finally {
    client.release();
  }
}
