import { sql, type TransactionQuery } from '@app/db'

export interface TouchOptions {
  query?: TransactionQuery
  client?: TransactionQuery['client']
  extra?: number
}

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
