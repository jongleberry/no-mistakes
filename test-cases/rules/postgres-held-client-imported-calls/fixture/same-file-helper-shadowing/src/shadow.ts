import { pool } from "./db";

export async function shadow(otherClient: any) {
  {
    const client = await pool.connect();
    async function finish(other: any) {
      {
        let client = other;
        client.release();
        await pool.query("select 1");
      }
    }
    await finish(otherClient);
    client.release();
  }
}

export async function caught(other: any) {
  {
    const client = await pool.connect();
    const alias = client;
    async function finish() {
      try {
        throw other;
      } catch (alias) {
        alias.release();
        await pool.query("select 1");
      }
    }
    await finish();
    client.release();
  }
}

export async function loop(others: any[]) {
  {
    const client = await pool.connect();
    const alias = client;
    async function finish() {
      for (const alias of others) {
        alias.release();
        await pool.query("select 1");
      }
    }
    await finish();
    client.release();
  }
}

export async function throwingShadow() {
  const client = await pool.connect();
  async function finish() {
    try {
      {
        let client = null;
        client.release();
      }
      client.release();
    } finally {
      await pool.query("select 1");
    }
  }
  await finish();
}
