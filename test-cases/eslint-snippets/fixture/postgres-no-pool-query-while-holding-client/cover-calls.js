import { Pool, escapeIdentifier } from "pg";
import * as pg from "pg";
import Redis from "ioredis";

const pool = new Pool({ host: "example.invalid" });
const box = {};
const name = "host";

function grab() {
  return pool.connect();
}

function grabBox() {
  return box.connect();
}

function mixed(flag) {
  if (flag) return pool;
  return new Pool({ host: "other.example.invalid" });
}

function spread(source) {
  return source;
}

const concise = () => pool;

function fromFetch() {
  return fetch("https://example.invalid").connect();
}

function callPool() {
  return pool();
}

function queryCall() {
  return pool.query("select 1");
}

function jsonCall() {
  return fetch("https://example.invalid").json();
}

function memberFetch() {
  return fetch("https://example.invalid").ok;
}

function memberUnknown(source) {
  return source.foo;
}

function memberHost() {
  return pool.host;
}

function ctorRef() {
  return pg.Pool;
}

export async function loadOrder(id, db) {
  const grabbed = await grab().connect();
  grabbed.release();
  const boxed = await grabBox().connect();
  boxed.release();
  const mixedClient = await mixed(true).connect();
  mixedClient.release();
  const sent = fetch("https://example.invalid/orders");
  const sentClient = await sent.connect();
  sentClient.release();
  const redis = Redis();
  const redisClient = await redis.connect();
  redisClient.release();
  const escaped = escapeIdentifier("id");
  const escapedClient = await escaped.connect();
  escapedClient.release();
  const named = (0, Redis)();
  const namedClient = await named.connect();
  namedClient.release();
  const copies = [pool];
  const spreadClient = await spread(...copies).connect();
  spreadClient.release();
  const conciseClient = await concise().connect();
  conciseClient.release();
  const fetchConnect = await fromFetch().connect();
  fetchConnect.release();
  const called = await callPool().connect();
  called.release();
  const queried = await queryCall().connect();
  queried.release();
  const json = await jsonCall().connect();
  json.release();
  const member = await memberFetch().connect();
  member.release();
  const unknownMember = await memberUnknown(pool).connect();
  unknownMember.release();
  const host = await memberHost().connect();
  host.release();
  const ctor = await ctorRef().connect();
  ctor.release();
  const rows = db.query("select 1");
  const rowClient = await rows.connect();
  rowClient.release();
  const computed = pool[name];
  const computedClient = await computed.connect();
  computedClient.release();
  const Ctor = pg.Pool;
  const constructed = new Ctor({ host: "member.example.invalid" });
  const client = await pool.connect();
  try {
    const label = "query";
    const ignored = box[label];
    await ignored();
    const { end: endPool } = pool;
    await endPool();
    let renamed = pool;
    renamed = box;
    await renamed();
    await constructed.query("select 1");
    return await client.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
