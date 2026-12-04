import { begin } from '@example/storage'
import { openClient } from './factory'

export async function unrelatedFactory() {
  const client = await openClient()
  await begin({ client })
  await client.query('TRUNCATE demo_records')
}
