import * as db from '@workspace/db'
import { Pool } from 'pg'
export async function namespaced() {
  const client = await new db.Pool().connect()
  await client.query('TRUNCATE chain_namespaced_constructor')
}
export async function optional(pool: Pool) {
  const client = await pool?.connect()
  await client.query('TRUNCATE chain_optional_call')
}
export async function cyclic() {
  const first = await second.next()
  const second = await first.next()
  await first.query('TRUNCATE chain_cycle')
}
export async function wrapped(shared: Pool) {
  const client = await (shared as Pool).connect()
  await client.query('TRUNCATE chain_wrapped')
}
