import { redis as bunRedis } from "bun";

export const sessionCache = Bun.redis;

export async function readGlobalCache(key: string) {
  return Bun.redis.get(key);
}

export async function readImportedCache(key: string) {
  return bunRedis.get(key);
}
