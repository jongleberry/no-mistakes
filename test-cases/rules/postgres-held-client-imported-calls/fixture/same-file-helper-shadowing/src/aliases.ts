import { pool } from "./db";

export async function inside() {
  const client = await pool.connect();
  const alias = client;
  async function finish() {
    alias.release();
    await pool.query("select 1");
  }
  {
    const alias = null;
    await finish();
  }
}

export async function after() {
  const client = await pool.connect();
  const alias = client;
  async function finish() {
    alias.release();
    await pool.query("select 1");
  }
  {
    const alias = null;
  }
  await finish();
}

export async function assigned() {
  const client = await pool.connect();
  {
    let alias;
    alias = client;
    async function finish() {
      alias.release();
      await pool.query("select 1");
    }
    {
      const alias = null;
      await finish();
    }
  }
}
