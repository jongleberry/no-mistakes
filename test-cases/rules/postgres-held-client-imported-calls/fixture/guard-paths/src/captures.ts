import { pool } from "./db";

export async function first(replacement, other) {
  let client = await pool.connect();
  const [alias] = [client, (client = replacement)];
  alias.release();
  await pool.query("first");
}

export async function later(replacement, other) {
  let client = await pool.connect();
  const [, alias] = [(client = replacement), client];
  alias.release();
  await pool.query("later");
}

export async function block(replacement, other) {
  let client = await pool.connect();
  other.release((() => { { let client; client = 1; } })());
  client.release();
  await pool.query("block");
}

export async function hoisted(replacement, other) {
  let client = await pool.connect();
  other.release((function () { client = 1; { var client; } })());
  client.release();
  await pool.query("hoisted");
}

export async function escaped(replacement, other) {
  let client = await pool.connect();
  other.release((() => { { let client; } client = replacement; })());
  client.release();
  await pool.query("escaped");
}

export async function deferred(replacement, other) {
  let client = await pool.connect();
  other.release(() => { client = replacement; });
  client.release();
  await pool.query("deferred");
}

export async function loopLocal(replacement, other) {
  let client = await pool.connect();
  other.release((() => { for (let client of []) client = 1; })());
  client.release();
  await pool.query("loopLocal");
}

export async function caught(replacement, other) {
  let client = await pool.connect();
  other.release((() => { try { throw 1; } catch (client) { client = 2; } })());
  client.release();
  await pool.query("caught");
}

export async function detached(replacement) {
  let client = await pool.connect();
  const [alias] = [client, (client = replacement)];
  client.release();
  await pool.query("detached");
}
