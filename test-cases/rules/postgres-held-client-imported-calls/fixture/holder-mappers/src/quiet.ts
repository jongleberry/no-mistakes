import { auditPool, pool } from "./db";
import { notify } from "./notify";

const SELECT = "SELECT 1 FROM orders WHERE id = $1";

export async function onTheClient(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => client.query(SELECT, [id])));
    await Promise.all(ids.map(async (id) => id.trim()));
  } finally {
    client.release();
  }
}

export async function onAnotherPool(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => auditPool.query(SELECT, [id])));
  } finally {
    client.release();
  }
}

export async function afterRelease(ids: string[]) {
  const client = await pool.connect();
  try {
    await client.query("SELECT 1");
  } finally {
    client.release();
  }
  await Promise.all(ids.map((id) => pool.query(SELECT, [id])));
}

export async function beforeCheckout(urls: string[]) {
  const responses = await Promise.all(urls.map((url) => fetch(url)));
  const client = await pool.connect();
  try {
    await client.query("SELECT $1", [responses.length]);
  } finally {
    client.release();
  }
}

// These queries were queued before the checkout, so they do not wait for this client.
export async function startedBeforeCheckout(ids: string[]) {
  const tasks = ids.map((id) => pool.query(SELECT, [id]));
  const client = await pool.connect();
  try {
    await Promise.all(tasks);
  } finally {
    client.release();
  }
}

export async function releasedInMapper(url: string) {
  const client = await pool.connect();
  await Promise.all(
    [url].map(async (item) => {
      client.release();
      await fetch(item);
    }),
  );
}

export async function raceAfterSuspension(ids: string[], wait: () => Promise<void>) {
  const client = await pool.connect();
  await Promise.race(
    ids.map(async (id) => {
      await wait();
      await pool.query(SELECT, [id]);
    }),
  );
  client.release();
}

export async function syncMapper(ids: string[]) {
  const client = await pool.connect();
  const keys = ids.map((id) => id.trim());
  await client.query(SELECT, keys);
  client.release();
}

export async function releasedBeforeJoin(urls: string[]) {
  const client = await pool.connect();
  const tasks = [...urls].map((url) => fetch(url));
  client.release();
  await Promise.all(tasks);
}

export async function withoutClient(urls: string[]) {
  await Promise.all(urls.map(notify));
}

// The rule cannot tell which function the mapper is.
export async function unknownMapper(ids: string[], load: (id: string) => Promise<void>) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map(load));
  } finally {
    client.release();
  }
}

export async function suppressed(ids: string[]) {
  const client = await pool.connect();
  try {
    // no-mistakes-disable-next-line postgres-held-client-imported-calls
    await Promise.all(ids.map((id) => pool.query(SELECT, [id])));
  } finally {
    client.release();
  }
}

export async function filteredOnTheClient(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.filter(Boolean).map((id) => client.query(SELECT, [id])));
  } finally {
    client.release();
  }
}

export async function filteredAfterOnTheClient(ids: string[]) {
  const client = await pool.connect();
  async function load() {
    await Promise.all(ids.map((id) => client.query(SELECT, [id])).filter(Boolean));
  }
  try {
    await load();
    await Promise.all(ids.map((id) => client.query(SELECT, [id])).filter(Boolean));
    await Promise.all(ids.map((id) => [client.query(SELECT, [id])]).flat());
    await Promise.all(ids.map((id) => id.trim()).map((id) => client.query(SELECT, [id])));
  } finally {
    client.release();
  }
}
