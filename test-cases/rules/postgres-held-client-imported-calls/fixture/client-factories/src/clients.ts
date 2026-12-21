import * as bunRuntime from "bun";
import { RedisClient, redis, sql } from "bun";
import * as delivery from "@example/delivery";
import * as local from "@example/local";

export const courier = delivery.client;
export const preview = local.client;

export function makeCache() {
  return Bun.redis;
}

export const makeImportedCache = () => redis;

export const makeNamespaceCache = () => bunRuntime.redis;

export const makeConstructedCache = () => new RedisClient();

export function makePreview() {
  return Bun.sql;
}

export const makeImportedSql = () => sql;

export const makeShadowedCache = (redis: { get(key: string): Promise<void> }) => redis;

export function makeRecursiveCache(): { get(key: string): Promise<void> } {
  return makeRecursiveCache();
}
