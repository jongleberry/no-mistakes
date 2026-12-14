import { pool } from "./db";

export async function receiver(prepare, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap((await prepare())?.value, pool.query("select 1"));
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function branches(flag, left, right, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(flag ? await left() : await right(), pool.query("select 2"));
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function beforeLeft(flag, left, right, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(flag ? await left(pool.query("select 3")) : await right());
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function beforeRight(flag, left, right, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(flag ? await left() : await right(pool.query("select 4")));
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function skipped(flag, prepare, left, right, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(
        prepare?.value!,
        prepare?.value!(await left())?.[await right()],
        flag ? null : await right(),
        pool.query("select 5"),
      );
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function callee(prepare, left, right, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(prepare(await left())?.(await right()), pool.query("select 6"));
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}
