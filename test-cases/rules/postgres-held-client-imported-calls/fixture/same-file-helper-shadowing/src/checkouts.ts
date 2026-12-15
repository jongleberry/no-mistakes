import { auditPool, pool } from "./db";

const client = await auditPool.connect();

async function finish() {
  client.release();
  await pool.query("select 1");
}

export async function shadowedTwoPools() {
  const client = await pool.connect();
  const other = await auditPool.connect();
  await finish();
  client.release();
  other.release();
}

export async function shadowedSinglePool() {
  const client = await pool.connect();
  await finish();
  client.release();
}

export async function blockLocalShadow(client: unknown) {
  {
    const client = await pool.connect();
    async function releaseThenQuery() {
      client.release();
      await pool.query("select 1");
    }
    await releaseThenQuery();
  }
}

export async function blockLocalControl() {
  {
    const client = await pool.connect();
    async function queryOnly() {
      await pool.query("select 1");
    }
    await queryOnly();
    client.release();
  }
}

export async function blockLocalInIf(enabled: boolean) {
  if (enabled) {
    const client = await pool.connect();
    async function releaseThenQuery() {
      client.release();
      await pool.query("select 1");
    }
    await releaseThenQuery();
  }
}

export async function blockLocalOtherBinding() {
  const client = await auditPool.connect();
  async function releaseOuter() {
    client.release();
    await pool.query("select 1");
  }
  {
    const client = await pool.connect();
    await releaseOuter();
    client.release();
  }
  client.release();
}
