import { beginTransaction, write } from '@demo/database'
import * as catalog from './catalog.mts'
import { load, previous, options } from './catalog.mts'
import { zone } from './forward.mts'
import { listing, details, reserve } from './queries.mts'

export async function browse(ref) {
  const entry = await catalog.load(ref)
  const records = await options(entry)
  const chosen = records.find(value => value.hint)
  const item = await load(chosen.hint)
  const region = zone(item)
  const choices = await options(region)
  const { hint } = choices[0]!
  const code = typeof item.sku === 'string' ? item.sku : item.sku.value
  const { rows } = await write(listing(region, code)) // CLEAN
  const prior = rows[0] ? null : await previous(hint)
  const label = rows[0]?.code ?? prior ?? item.extra?.code
  await using session = await beginTransaction()
  await session(details(label)) // CLEAN
  await session(reserve(label)) // LOCK
}

export async function search(ref) {
  const item = await catalog.directClient(ref)
  const area = catalog.section(item)
  const list = await catalog.ranked(area)
  const { code } = list[0]!
  await write(details(code)) // CLEAN
}
