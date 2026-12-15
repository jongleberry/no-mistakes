import { withTransaction } from "@example/transactions";
import { Pool } from "pg";

const pool = new Pool();

function schedule() {
  return Promise.resolve().then(() => pool.query("select 1"));
}

export async function transaction(ok) {
  await withTransaction(pool, async () => {
    const pending = schedule();
    if (ok) await pending;
  });
}

export async function exclusive(ok) {
  const client = await pool.connect();
  if (ok) {
    const pending = schedule();
    client.release();
    await pending;
  } else {
    await other();
    client.release();
  }
}

async function other() {}

export async function repeated(flags) {
  await withTransaction(pool, async () => {
    for (const flag of flags) {
      if (flag) {
        const pending = schedule();
      } else {
        await other();
      }
    }
  });
}
