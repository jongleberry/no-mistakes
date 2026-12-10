import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const cache = new Redis("redis://example.invalid");

const service = {
  async call(target, _options) {
    await target.get("key");
  },
};

async function dispatch(target, arg, options) {
  await target.call(arg, options);
}

export async function run() {
  const client = await pool.connect();
  try {
    await dispatch(service, cache, {});
  } finally {
    client.release();
  }
}
