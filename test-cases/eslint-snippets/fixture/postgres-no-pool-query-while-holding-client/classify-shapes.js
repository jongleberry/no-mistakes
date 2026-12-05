import { Pool, escapeIdentifier } from "pg";
import * as pg from "pg";
import pgDefault from "pg";
import Redis from "ioredis";

const pool = new Pool({ host: "example.invalid" });
const audit = new pgDefault.Pool({ host: "audit.example.invalid" });
const Ctor = Pool;
const fromMember = pg.Pool;
const fresh = new fromMember({ host: "member.example.invalid" });
const query = pool.query;
const name = "host";
const computed = pool[name];
const box = {};
const list = [pool];
const pending = fetch("https://example.invalid/orders");
const viaFetch = fetch;
const fetched = viaFetch("https://example.invalid/orders/2");
const otherConnect = box.connect();
const fetchConnect = fetch.connect();
const foreignCall = Redis();
const escaped = escapeIdentifier("id");
const memberForeign = Redis.prototype;
const host = pool.host;
let uninitialized;
const logical = pool ?? audit;
const arrow = () => pool;

function makePool() {
  return new Pool({ host: "made.example.invalid" });
}

function identity(source) {
  return source;
}

function* yielded() {
  return yield pool;
}

function touchCycle() {
  const cycleA = cycleB;
  const cycleB = cycleA;
  return cycleA;
}

export async function loadOrder(id, db) {
  const produced = yielded();
  const early = await produced.connect();
  early.release();
  const made = await makePool().connect();
  await makePool().query("select 1");
  made.release();
  const extra = arrow();
  const passed = await identity(audit).connect();
  passed.release();
  const unknownClient = await db.connect();
  unknownClient.release();
  const blank = uninitialized;
  const cycle = touchCycle();
  void {
    Ctor,
    fresh,
    query,
    computed,
    list,
    pending,
    fetched,
    otherConnect,
    fetchConnect,
    foreignCall,
    escaped,
    memberForeign,
    host,
    logical,
    extra,
    blank,
    cycle,
    box,
  };
  const client = await pool.connect();
  try {
    await audit.query("select 1");
    return await client.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
