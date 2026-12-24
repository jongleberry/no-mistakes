import type { Pool, PoolClient } from 'pg'
import type { MaybeClient, Plain, Source } from './types'
type LocalClient = PoolClient | undefined
interface Context { client: PoolClient | null }
declare function maybeRun(work: ((client: PoolClient) => Promise<void>) | undefined): void
declare function runMaybe(work: (client: PoolClient | null) => Promise<void>): void

export async function orUndefined(client: PoolClient | undefined) {
  await client?.query('TRUNCATE or_undefined')
}
export async function orNull(client: PoolClient | null) {
  if (!client) throw new Error('no client')
  await client.query('TRUNCATE or_null')
}
export async function nullFirst(client: null | PoolClient) {
  await client!.query('TRUNCATE null_first')
}
export async function either(client: Pool | PoolClient | undefined) {
  await client?.query('TRUNCATE either_executor')
}
export async function optionalNull(client?: PoolClient | null) {
  await client?.query('TRUNCATE optional_null')
}
export async function defaultNull(client: PoolClient | null = null) {
  await client?.query('TRUNCATE default_null')
}
export async function grouped(client: (PoolClient | null) | undefined) {
  await client?.query('TRUNCATE grouped_union')
}
export async function localAlias(client: LocalClient) {
  await client?.query('TRUNCATE local_alias')
}
export async function importedAlias(client: MaybeClient) {
  await client?.query('TRUNCATE imported_alias')
}
export async function property(context: Context) {
  await context.client?.query('TRUNCATE context_property')
}
export async function maybeContext(context: { client: PoolClient } | undefined) {
  await context?.client.query('TRUNCATE maybe_context')
}
export async function returned(source: Source) {
  const client = await source.acquire()
  await client?.query('TRUNCATE returned_client')
}
export async function destructuredInline({ client }: { client: PoolClient | null }) {
  await client?.query('TRUNCATE destructured_inline')
}
export async function orVoid(client: PoolClient | void) {
  if (client) await client.query('TRUNCATE or_void')
}
maybeRun(async (client) => { await client.query('TRUNCATE nullable_callback') })
runMaybe(async (client) => { await client?.query('TRUNCATE callback_parameter') })
export async function nullableReceiver(nullableSource: Plain | null) {
  const client = await nullableSource!.acquire()
  await client.query('TRUNCATE nullable_receiver')
}
