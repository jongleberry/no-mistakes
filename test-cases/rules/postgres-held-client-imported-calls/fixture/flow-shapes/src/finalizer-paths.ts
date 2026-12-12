import { pool } from "./db";

export async function separate(stop, other, url) {
  let client = await pool.connect();
  try {
    if (stop) {
      client = other;
      return;
    }
  } finally {
    void stop;
  }
  client.release();
  await fetch(url);
}

export async function rejected(url) {
  const client = await pool.connect();
  try {
    async function finish() {
      client.release(await fetch(url));
    }
    await finish();
  } catch {
    await pool.query("select 1");
    client.release();
  }
}

export async function suspended(prepare, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(await prepare(), pool.query("select 2"));
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function changed(stop, other, url) {
  let client = await pool.connect();
  try {
    if (stop) {
      client = other;
      return;
    }
  } finally {
    client = other;
  }
  client.release();
  await fetch(url);
}

export async function early(prepare, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(
        async () => await prepare(),
        async function deferred() { await prepare(); },
        pool.query("select 3"),
        await prepare(),
      );
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function same(stop, url) {
  const client = await pool.connect();
  try {
    if (stop) return;
  } finally {
    client.release();
  }
  await fetch(url);
}

export async function conditional(enabled, prepare, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(
        enabled && await prepare(),
        enabled ? await prepare() : null,
        prepare?.(await prepare()),
        pool.query("select 4"),
      );
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function nestedFinalizers(stop, other, url) {
  let client = await pool.connect();
  try {
    if (stop) {
      client = other;
      return;
    }
  } finally {
    try {
      if (stop) {
        client = other;
        return;
      }
    } finally {
      try {
        if (stop) {
          client = other;
          return;
        }
      } finally {
        void stop;
      }
    }
  }
  client.release();
  await fetch(url);
}
