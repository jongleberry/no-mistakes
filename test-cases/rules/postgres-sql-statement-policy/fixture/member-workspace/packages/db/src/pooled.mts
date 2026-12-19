import { Pool } from 'pg'
export async function pooled() {
  const client = await new Pool().connect()
  await client.query('TRUNCATE local_driver')
}
