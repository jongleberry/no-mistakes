import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

const service = {
  async apply() {},
};

async function dispatch(target) {
  await target.apply();
}

export async function run() {
  const client = await pool.connect();
  try {
    await dispatch(service);
  } finally {
    client.release();
  }
}
