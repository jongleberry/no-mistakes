import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function notify() {
  await fetch("https://example.invalid/notify");
}

async function helper(flag) {
  let pending;
  if (flag) pending = notify();
  await pending;
}

export async function publishOrder(flag) {
  const client = await pool.connect();
  try {
    await helper(flag);
  } finally {
    client.release();
  }
}
