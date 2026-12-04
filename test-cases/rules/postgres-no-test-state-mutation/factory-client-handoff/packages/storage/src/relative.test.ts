import { begin } from '@example/storage'
import { openClient } from './factory'

export async function relativeFactory() {
  const client = await openClient()
  await begin({ client })
  await client.query('TRUNCATE demo_records')
}

export async function relativeFactoryWithMemberWrite() {
  const client = await openClient()
  const options = { client }
  await begin(options)
  const holder = options
  holder.client.query = async (_text: string) => {}
  await client.query('TRUNCATE demo_records')
}
