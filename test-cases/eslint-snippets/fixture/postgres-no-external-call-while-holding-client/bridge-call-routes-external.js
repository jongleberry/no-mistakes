import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const cache = new Redis("redis://example.invalid");

async function runBoth(task, pgTarget, extTarget) {
  await task.call(null, pgTarget);
  await task.call(null, extTarget);
}

async function mid(target, task) {
  await task.call(null, target);
}

async function forward(target, task) {
  await mid(target, task);
}

export async function work() {
  const client = await pool.connect();
  try {
    await runBoth(
      async (x) => {
        await x.query("select 1");
      },
      client,
      cache,
    );
    await forward(cache, async (x) => {
      await x.get("key");
    });
  } finally {
    client.release();
  }
}
