import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function run(task) {
  await task();
}

async function viaParam(task) {
  await run(task);
}

async function viaGlobal(task) {
  await run(task);
}

async function both(task) {
  await viaParam(task);
  await viaGlobal(fetch);
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await both(async () => {});
  } finally {
    client.release();
  }
}
