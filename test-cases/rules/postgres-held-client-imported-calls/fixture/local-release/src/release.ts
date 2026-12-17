import { pool } from "./db";

export async function quiet() {
  const client = await pool.connect();
  const noop = { release() {} };
  try {
    noop.release();
    client.release();
  } finally {
    await pool.query("select 1");
  }
}

export async function throwing() {
  const client = await pool.connect();
  const other = { release() { throw new Error("cleanup"); } };
  try {
    other.release();
    client.release();
  } finally {
    await pool.query("select 2");
  }
}

export async function aliased() {
  const client = await pool.connect();
  const noop = { release() {} };
  const alias = noop;
  alias.release = () => { throw new Error("replaced"); };
  try {
    noop.release();
    client.release();
  } finally {
    await pool.query("select 3");
  }
}

export async function unresolved(other: { release(): void }) {
  const client = await pool.connect();
  try {
    other.release();
    client.release();
  } finally {
    await pool.query("select 4");
  }
}

export async function shadowed() {
  const client = await pool.connect();
  const noop = { release() {} };
  try {
    const noop = { release() { throw new Error("shadow"); } };
    noop.release();
    client.release();
  } finally {
    await pool.query("select 5");
  }
}
