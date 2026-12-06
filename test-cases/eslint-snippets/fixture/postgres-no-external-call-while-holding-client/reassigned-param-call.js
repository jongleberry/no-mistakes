import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function runMember(target, fallback) {
  target = fallback;
  await target.get("key");
}

async function runCall(fn, fallback) {
  fn = fallback;
  await fn();
}

async function runForward(fn, fallback) {
  fn = fallback;
  await runCall(fn, fallback);
}

export async function run(unknownFallback) {
  const client = await pool.connect();
  try {
    await runMember(client, unknownFallback);
    await runCall(() => client.query("select 1"), unknownFallback);
    await runForward(() => client.query("select 1"), unknownFallback);
  } finally {
    client.release();
  }
}
