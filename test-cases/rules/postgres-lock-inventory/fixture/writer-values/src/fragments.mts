import { write } from '@data-stores/psql'
import { getIntentOwner } from './data.mts'
import { getLock, lock, selectOwner } from './queries.mts'

export async function fromCall(key) {
  const clause = await getLock()
  await write(selectOwner(key, clause)) // GAP
}

export async function alternative(key) {
  const intent = await getIntentOwner({ key })
  const value = intent ?? lock
  await write(selectOwner(key, value)) // GAP
}

export async function written(key) {
  const data = await getIntentOwner({ key })
  data.owner = lock
  await write(selectOwner(key, data.owner)) // GAP
}

export async function mixed(key) {
  const { rows } = await write(selectOwner(key, key))
  const row = rows[0]
  row.owner = lock
  const fallback = await getIntentOwner({ key })
  const value = row.owner ?? fallback
  await write(selectOwner(key, value)) // GAP
}
