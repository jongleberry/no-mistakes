import pgEquals = require("pg");
import * as pgNs from "pg";
import pgDefault from "pg";
import type { Client, PoolClient } from "pg";
import type { Redis } from "ioredis";

type DbPool = pgNs.Pool;

export async function loadOrder(
  pool: pgNs.Pool,
  aliased: DbPool,
  client: PoolClient,
  raw: Client,
  redis: Redis,
  missing: NotAType,
  id: string,
) {
  const equalsPool = new pgEquals.Pool({ host: "example.invalid" });
  const typedEquals: pgEquals.Pool = equalsPool;
  const pgMod = pgDefault;
  const fallback = new pgDefault.Pool({ host: "audit.example.invalid" });
  const moduleClient = await pgMod.connect();
  moduleClient.release();
  const equalsClient = await typedEquals.connect();
  equalsClient.release();
  const fromMissing = await missing.connect();
  fromMissing.release();
  const fromRedis = await redis.connect();
  fromRedis.release();
  const fromClient = await client.connect();
  fromClient.release();
  const fromRaw = await raw.connect();
  fromRaw.release();
  const held = await pool.connect();
  const fromAlias = await aliased.connect();
  fromAlias.release();
  try {
    return await held.query("select id from orders where id = $1", [id]);
  } finally {
    held.release();
    equalsPool.end();
    fallback.end();
  }
}
