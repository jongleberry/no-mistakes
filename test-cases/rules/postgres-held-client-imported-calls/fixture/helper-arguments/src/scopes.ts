import { pool } from "./db";

export async function parameter(other) {
  const client = await pool.connect();
  function finish() {
    other.release(((client: string) => new Error(client += " failed"))("worker"));
  }
  await finish();
  client.release();
  await pool.query("parameter");
}

export async function local(other) {
  const client = await pool.connect();
  function finish() {
    other.release((function () { let client = ""; return client += " failed"; })());
  }
  await finish();
  client.release();
  await pool.query("local");
}

export async function captured(other, replacement) {
  let client = await pool.connect();
  function finish() {
    other.release((() => client = replacement)());
  }
  await finish();
  client.release();
  await pool.query("captured write");
}
