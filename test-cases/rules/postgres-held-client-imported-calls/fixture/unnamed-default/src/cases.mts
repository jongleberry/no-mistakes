import { beginTransaction as begin, replica } from './db.mts'

export async function defaultFirst() {
  await using tx = await begin()
  await begin(replica)
}

export async function explicitFirst() {
  await using tx = await begin(replica)
  await begin()
}
