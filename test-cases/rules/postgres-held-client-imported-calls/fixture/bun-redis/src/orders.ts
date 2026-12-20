import bunDefault, * as bunRuntime from "bun";
import { hash, redis, RedisClient, SQL, sql } from "bun";
import { readGlobalCache, readImportedCache, sessionCache } from "./cache";
import { pool } from "./db";
import { readShadowedModuleCache } from "./shadowed-bun";

export async function loadOrderSummary(orderId: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [orderId]);
    await Bun.redis.get(`order:${orderId}`);
    await globalThis.Bun.redis.set(`order:${orderId}`, "open");
    const sharedCache = Bun.redis;
    await sharedCache.get(`shared:${orderId}`);
    await sessionCache.get(`session:${orderId}`);
    const bunClient = new Bun.RedisClient("redis://cache.example.invalid:6379");
    await bunClient.get(`client:${orderId}`);
    const globalBunClient = new globalThis.Bun.RedisClient("redis://cache.example.invalid:6379");
    await globalBunClient.get(`global-client:${orderId}`);
    await redis.get(`named:${orderId}`);
    const importedClient = new RedisClient("redis://cache.example.invalid:6379");
    await importedClient.get(`imported:${orderId}`);
    await bunRuntime.redis.get(`ns:${orderId}`);
    const nsClient = new bunRuntime.RedisClient("redis://cache.example.invalid:6379");
    await nsClient.get(`ns-client:${orderId}`);
    await bunDefault.redis.get(`default:${orderId}`);
    await readGlobalCache(orderId);
    await readImportedCache(orderId);

    // Counter-cases: non-Redis bun exports, Bun.sql (out of scope), shadowed Bun, detached call.
    await sql.unsafe("select 1");
    const bunSqlClient = new SQL("postgres://db.example.invalid/app");
    await bunSqlClient.unsafe("select 1");
    await Bun.sql.unsafe("select 1");
    const localTimer = new Date();
    const localUrl = new Bun.Transpiler({});
    const localOther = new Object();
    const unrelatedFactory = { RedisClient: class {} };
    const localUnrelated = new unrelatedFactory.RedisClient();
    void localTimer;
    void localUrl;
    void localOther;
    void localUnrelated;
    hash(orderId);
    await readShadowedModuleCache(orderId);
    Bun.redis.get(`detached:${orderId}`);
  } finally {
    client.release();
  }
  await Bun.redis.get(`after:${orderId}`);
}

export async function loadWithShadowedBun(
  orderId: string,
  Bun: { redis: { get: (key: string) => Promise<string | null> } },
) {
  const client = await pool.connect();
  try {
    await Bun.redis.get(`shadowed:${orderId}`);
  } finally {
    client.release();
  }
}
