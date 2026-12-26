import { sql, type TransactionQuery } from '@app/db'

export interface TouchOptions {
  query?: TransactionQuery
  client?: TransactionQuery['client']
  extra?: number
  expectedId?: string
  flag?: boolean
}

declare function findItem(id: string): Promise<{ id: string } | null>

export async function touch(options: TouchOptions = {}) {
  if (!options.query) return
  await options.query(sql`UPDATE items SET touched = true`)
}

export async function touchClient(options: TouchOptions = {}) {
  if (!options.client) return
  await options.client(sql`UPDATE items SET touched = true`)
}

export async function touchMerged(id: string, options: TouchOptions = {}) {
  const opts = options ?? {}
  await touch({ ...opts, extra: 1 })
  if (opts.query) {
    await opts.query(sql`UPDATE items SET seen = true WHERE id = ${id}`)
  }
}

export async function lockInOptions(options: TouchOptions = {}) {
  if (!options.query) return
  await options.query(sql`SELECT id FROM items FOR UPDATE`)
}

export async function lockInClient(options: TouchOptions = {}) {
  if (!options.client) return
  await options.client(sql`SELECT id FROM items FOR UPDATE`)
}

export async function touchRestCopy(
  id: string,
  { query, ...rest }: TouchOptions = {},
) {
  const merged = { ...rest, query }
  if (!query) return null
  const found = await findItem(id)
  if (!found || (merged.expectedId && merged.expectedId !== found.id)) {
    return null
  }
  await touch({ ...merged, flag: false })
  return found
}

export async function touchRestClientEscape(
  _id: string,
  { query, ...rest }: TouchOptions = {},
) {
  const merged = { ...rest, query }
  await touch(merged)
  return merged.client
}

export async function spreadOverwriteHelper(
  options: TouchOptions,
  query: TransactionQuery,
) {
  const copied = { ...options, extra: 1 }
  const merged = { query, ...copied }
  await touch(merged)
}

export async function repeatedSpreadHelper(
  options: TouchOptions,
  query: TransactionQuery,
) {
  const a0 = { ...options, query }
  const a1 = { ...a0, ...a0 }
  const a2 = { ...a1, ...a1 }
  const a3 = { ...a2, ...a2 }
  const a4 = { ...a3, ...a3 }
  await touch(a4)
}
