import { withTransaction } from "@example/transactions";
import { Pool } from "pg";

const pool = new Pool();

function schedule() {
  return Promise.resolve().then(() => pool.query("select 1"));
}

async function work() {
  const pending = schedule();
  await pending;
}

async function direct() {
  await schedule();
}

export async function nested() {
  await withTransaction(pool, async () => {
    const task = work();
    await task;
    await direct();
  });
  await withTransaction(pool, async () => {
    void work();
  });
}

export async function requests(url, ok) {
  await withTransaction(pool, async client => {
    const unused = fetch(url);
    const request = fetch(url);
    void request.catch(console.error);
    const conditional = fetch(url);
    if (ok) await conditional;
    const unknown = fetch(url);
    await forward(unknown);
    const deferred = schedule();
    await client.query("select 1");
  });
}

export async function earlier() {
  const client = await pool.connect();
  while (true) {
    await other();
    const pending = schedule();
    client.release();
    break;
  }
}

export async function opposite() {
  const client = await pool.connect();
  while (true) {
    if (flag()) {
      const pending = schedule();
      client.release();
      break;
    } else {
      await other();
    }
  }
}

export async function repeat() {
  const client = await pool.connect();
  while (flag()) {
    if (flag()) {
      const pending = schedule();
    } else {
      await other();
    }
  }
  client.release();
}

export async function cleanup() {
  const client = await pool.connect();
  try {
    const pending = schedule();
    return pending;
  } finally {
    client.release();
  }
}

export async function explicit() {
  const client = await pool.connect();
  try {
    const pending = schedule();
    return await pending;
  } finally {
    client.release();
  }
}

export async function settlement() {
  const client = await pool.connect();
  const pending = schedule();
  return pending.finally(() => client.release());
}

export async function oppositeAfterMarker() {
  const client = await pool.connect();
  while (true) {
    if (flag()) {
      const pending = schedule();
      const marker = 1;
      client.release();
      break;
    } else {
      await other();
    }
  }
}

export async function captured(url) {
  await withTransaction(pool, async client => {
    const request = fetch(url);
    const consume = () => request;
    await consume();
    await client.query("select 1");
  });
}

export async function intervening() {
  const client = await pool.connect();
  while (flag()) {
    const pending = schedule();
    const marker = 1, result = await pending;
    client.release();
    break;
  }
}
