import { Pool } from "pg";

const pool = new Pool();
const auditPool = new Pool();

export async function fresh() {
  const auditClient = await auditPool.connect();
  const client = await pool.connect();
  async function finish() {
    try {
      auditClient.release();
      client.release();
    } finally {
      await pool.query("select 1");
    }
  }
  await finish();
}

export async function alreadyReleased() {
  const auditClient = await auditPool.connect();
  const client = await pool.connect();
  auditClient.release();
  async function finish() {
    try {
      auditClient.release();
      client.release();
    } finally {
      await pool.query("select 1");
    }
  }
  await finish();
}

export async function throwingArgument() {
  const auditClient = await auditPool.connect();
  const client = await pool.connect();
  async function finish() {
    try {
      auditClient.release(getError());
      client.release();
    } finally {
      await pool.query("select 1");
    }
  }
  await finish();
}
