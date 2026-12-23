import type { PoolClient } from 'pg'
import type { Cache, MaybeClient, Nothing } from './types'
interface Context { client: PoolClient | null }

// The other member can run the call, so nothing proves an executor.
export async function orText(client: PoolClient | string | null) {
  await client.query('TRUNCATE or_text')
}
export async function orCache(client: PoolClient | Cache | undefined) {
  await client?.query('TRUNCATE or_cache')
}
export async function orUnknown(client: PoolClient | unknown) {
  await client.query('TRUNCATE or_unknown')
}
export async function orVoid(client: PoolClient | void) {
  await client.query('TRUNCATE or_void')
}
export async function orAliasedNothing(client: PoolClient | Nothing) {
  await client?.query('TRUNCATE or_aliased_nothing')
}

// No member is an executor.
export async function nothing(client: null | undefined) {
  await client.query('TRUNCATE nothing')
}
export async function onlyNull(client: null) {
  await client.query('TRUNCATE only_null')
}
export async function cacheOnly(cache: Cache | null) {
  await cache?.query('TRUNCATE cache_only')
}

// The same nullable executors with a permitted statement stay clean.
export async function cleanUndefined(client: PoolClient | undefined) {
  await client?.query('SELECT id FROM posts')
}
export async function cleanAlias(client: MaybeClient) {
  await client?.query('SELECT id FROM posts')
}

// A destructured parameter with a named type is not followed, with or without null.
export async function destructuredNamed({ client }: Context) {
  await client?.query('TRUNCATE destructured_named')
}
