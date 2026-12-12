import { pool } from "./db";
import { Pool } from "pg";

const otherPool = new Pool();

export async function callbacks(urls, done) {
  const client = await pool.connect();
  async function finish() {
    await Promise.all(urls.map((url) => fetch(url)));
    await Promise.all(urls.map(() => pool.query("select 1")));
    client.release();
    await fetch(done);
    await pool.query("select 2");
  }
  await finish();
}

export async function local(url) {
  const client = await pool.connect();
  async function finish() {
    const client = await otherPool.connect();
    client.release();
    await fetch(url);
  }
  await finish();
  client.release();
}

export async function switchBreak(mode, url) {
  const client = await pool.connect();
  async function finish() {
    do {
      switch (mode) {
        case 1: break;
      }
      client.release();
    } while (await fetch(url));
    await fetch(url);
  }
  await finish();
}

export async function cleanup(flag, url) {
  const client = await pool.connect();
  async function finish() {
    do {
      try {
        if (flag) break;
      } finally {
        client.release();
      }
    } while (false);
    await fetch(url);
  }
  await finish();
}

export async function skippedCleanup(flag, url) {
  const client = await pool.connect();
  async function finish() {
    do {
      try {
        if (flag) break;
        client.release();
      } finally {
        await fetch(url);
      }
    } while (false);
  }
  await finish();
}

export async function early(flag, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      if (flag) return;
      client.release();
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function destructured(url) {
  const client = await pool.connect();
  async function finish({ resource: connection }) {
    connection.release();
    await fetch(url);
  }
  await finish({ resource: client });
}

export async function cleared(url) {
  const client = await pool.connect();
  async function finish(connection) {
    connection.release();
    connection = null;
    await fetch(url);
  }
  await finish(client);
}

export async function replaced(url, other) {
  const client = await pool.connect();
  async function finish(connection) {
    connection = other;
    connection.release();
    await fetch(url);
  }
  await finish(client);
}
export async function passed(url) {
  const client = await pool.connect();
  async function finish(connection) {
    connection.release();
    await fetch(url);
  }
  await finish(client);
}

export async function captured(client, url) {
  async function finish(connection) {
    connection.release();
    await fetch(url);
  }
  const run = finish.bind(null, client);
  {
    const client = await pool.connect();
    await run();
    client.release();
  }
}

export async function releaseArgument(url) {
  const client = await pool.connect();
  async function finish(connection) {
    connection.release(await fetch(url));
  }
  await finish(client);
}

export async function header(url) {
  const client = await pool.connect();
  async function finish() {
    while (await fetch(url)) break;
    client.release();
  }
  await finish();
}

export async function defaults(url) {
  const client = await pool.connect();
  async function finish(value = fetch(url)) {
    client.release();
  }
  await finish();
}
