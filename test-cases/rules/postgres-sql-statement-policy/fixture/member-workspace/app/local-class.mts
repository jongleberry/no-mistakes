import { Pool } from 'pg'
export async function local() {
  class Pool { async connect() { return { query(text: string) {} } } }
  const client = await new Pool().connect()
  await client.query('TRUNCATE local_class_shadow')
}
export type { Pool }
