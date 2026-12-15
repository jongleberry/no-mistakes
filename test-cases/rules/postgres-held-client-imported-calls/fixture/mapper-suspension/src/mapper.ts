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

export async function pendingCommit(wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap((await { value: 1 })?.value, pool.query("select 7"));
    });
    await client.query("COMMIT");
    client.release();
    return { tasks };
  }
  await finish();
}

export async function cacheHit(flag, cached, left, right, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(flag ? (cached ??= await left()) : await right(), pool.query("select 8"));
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function destructuring(out, getKey, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(([out[await getKey()]] = [pool.query("select 9")])?.length);
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function standaloneDestructuring(out, getKey, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap(([out[await getKey()]] = [pool.query("select 14")]));
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function standaloneLogical(cache, left, wrap) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await wrap((cache ||= await left()), pool.query("select 15"));
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function finalizer(wrap, prepare) {
  const client = await pool.connect();
  async function finish() {
    try {
      return [1].map(async () => {
        await wrap((await prepare())?.value, pool.query("select 10"));
      });
    } finally {
      client.release();
    }
  }
  await Promise.all(await finish());
}

export async function nested(wrap, prepare) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [1].map(async () => {
      await Promise.all([2].map(async () => {
        await wrap((await prepare())?.value, pool.query("select 11"));
      }));
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function returnedRace() {
  const client = await pool.connect();
  const gate = Promise.withResolvers<void>();
  async function finish() {
    return Promise.race([false, true].map(async slow => {
      await (slow ? gate.promise : Promise.resolve());
      if (slow) await pool.query("select 12");
    }));
  }
  await finish();
  client.release();
  gate.resolve();
}

export async function returnedAny() {
  const client = await pool.connect();
  const gate = Promise.withResolvers<void>();
  async function finish() {
    return Promise.any(Array.from([false, true], async slow => {
      await (slow ? gate.promise : Promise.resolve());
      if (slow) await pool.query("select 13");
    }));
  }
  await finish();
  client.release();
  gate.resolve();
}
