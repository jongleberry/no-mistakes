import { Pool } from '@stores/setup'
export async function pooled() {
  const pool = new Pool()
  const client = await pool.connect()
  await client.query('TRUNCATE pooled_table')
}
