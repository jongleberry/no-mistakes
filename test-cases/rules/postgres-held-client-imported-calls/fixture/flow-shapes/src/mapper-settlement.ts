import { pool } from "./db";

export async function race() {
  const client = await pool.connect();
  const gate = Promise.withResolvers<void>();
  async function finish() {
    await Promise.race([false, true].map(async (slow) => {
      await (slow ? gate.promise : Promise.resolve());
      if (slow) await pool.query("select 1");
    }));
    client.release();
    gate.resolve();
  }
  await finish();
}

export async function any() {
  const client = await pool.connect();
  const gate = Promise.withResolvers<void>();
  async function finish() {
    await Promise.any(Array.from([false, true], async (slow) => {
      await (slow ? gate.promise : Promise.resolve());
      if (slow) await pool.query("select 2");
    }));
    client.release();
    gate.resolve();
  }
  await finish();
}

export async function eager(values) {
  const client = await pool.connect();
  async function finish() {
    await Promise.race(values.map(async () => {
      await pool.query("select 3");
    }));
    client.release();
  }
  await finish();
}

export async function joined(values) {
  const client = await pool.connect();
  async function finish() {
    await Promise.allSettled(values.map(async () => {
      await Promise.resolve();
      await pool.query("select 4");
    }));
    client.release();
  }
  await finish();
}
