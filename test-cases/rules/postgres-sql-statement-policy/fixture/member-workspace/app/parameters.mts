import { Pool } from 'pg'
export async function fromParameter(pool: Pool) {
  const client = await pool.connect()
  await client.query('TRUNCATE param_pool')
}
