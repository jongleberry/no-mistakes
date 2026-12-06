import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function invoke(cb: () => Promise<unknown>) {
  await cb();
}

async function runSequence(client: { query: (sql: string) => Promise<unknown> }) {
  await invoke(async () => {
    await client.query("select 1");
  });
  await invoke(async () => {
    await fetch("https://example.invalid/ts-second");
  });
}

export async function run() {
  const client = await pool.connect();
  try {
    await runSequence(client);
  } finally {
    client.release();
  }
}
