import { Pool } from 'pg'
import type { PoolClient } from 'pg'
export async function direct(c: PoolClient) { await c.query('TRUNCATE control_direct') }
export async function direct_pool() {
  const client = await new Pool().connect()
  await client.query('TRUNCATE control_pool_connect')
}
