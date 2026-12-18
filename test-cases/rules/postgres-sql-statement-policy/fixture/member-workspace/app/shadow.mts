import { Pool } from 'pg'
export async function typed(pool: Pool) {
  const client = await pool.connect()
  await client.query('TRUNCATE shadow_typed')
}
export function other() {
  const pool = { connect: async () => ({ query(text: string) {} }) }
  return pool
}
