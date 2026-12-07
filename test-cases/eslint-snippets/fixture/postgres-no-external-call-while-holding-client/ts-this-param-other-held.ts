import { Pool, type PoolClient } from "pg";

const pool = new Pool({ host: "example.invalid" });
const otherPool = new Pool({ host: "other.example.invalid" });

async function releaseFirstAndFetch(
  this: void,
  first: PoolClient,
  _second: PoolClient,
  url: string,
) {
  first.release();
  await fetch(url);
}

export async function run() {
  const first = await pool.connect();
  const second = await otherPool.connect();
  try {
    await releaseFirstAndFetch(first, second, "https://example.invalid/ts-this-other");
  } finally {
    second.release();
  }
}
