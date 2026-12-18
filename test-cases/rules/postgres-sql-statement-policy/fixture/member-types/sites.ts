import type { PoolClient, Pool } from 'pg'
import type { Connection as Remote, Context } from './types'
interface Setup { client: PoolClient }
type Wrapper = { nested: Setup }
export function bounds(input: PoolClient) { input.query('TRUNCATE direct_table') }
export function firstSplit(setup: Setup) { setup.client.query('TRUNCATE interface_table') }
export function sizes(query: { client: PoolClient }) { query.client.query('TRUNCATE inline_table') }
export function deep(a: Wrapper) { a.nested.client.query('TRUNCATE nested_table') }
export function remote(c: Remote) { c.query('TRUNCATE remote_table') }
export function both(c: Pool | PoolClient) { c.query('TRUNCATE union_table') }
export const imported = (ctx: Context) => ctx.db.query('TRUNCATE context_table')
export function loose(c: any) { c.query('TRUNCATE loose_table') }
export function mixed(c: PoolClient | string) { c.query('TRUNCATE mixed_table') }
export function opaque(c: unknown) { c.query('TRUNCATE unknown_table') }
export function generic<T extends PoolClient>(c: T) { c.query('TRUNCATE generic_table') }
export function indexed(a: { [key: string]: PoolClient }) { a.db.query('TRUNCATE indexed_table') }
export function missing(c: Missing) { c.query('TRUNCATE missing_table') }
