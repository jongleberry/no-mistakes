// Form 4: recursive function holding a reasoned lock.
import { beginTransaction, sql, type TransactionQuery } from '@app/db'

export async function claim(
  id: string,
  options: { query?: TransactionQuery } = {},
) {
  if (!options.query) {
    await using transaction = await beginTransaction()
    await claim(id, { ...options, query: transaction })
    await transaction.commit()
    return
  }
  // lock-reason: prevents: double claim; writer: the other worker
  await options.query(sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`)
}

// Twins that must be reported.
export async function claimUnreasoned(
  id: string,
  options: { query?: TransactionQuery } = {},
) {
  if (!options.query) {
    await using transaction = await beginTransaction()
    await claimUnreasoned(id, { ...options, query: transaction })
    await transaction.commit()
    return
  }
  await options.query(sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`)
}

export async function claimIncompleteReason(
  id: string,
  options: { query?: TransactionQuery } = {},
) {
  if (!options.query) {
    await using transaction = await beginTransaction()
    await claimIncompleteReason(id, { ...options, query: transaction })
    await transaction.commit()
    return
  }
  // lock-reason: prevents: double claim
  await options.query(sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`)
}

export async function claimSiblingUnreasoned(
  id: string,
  options: { query?: TransactionQuery } = {},
) {
  if (!options.query) {
    await using transaction = await beginTransaction()
    await claimSiblingUnreasoned(id, { ...options, query: transaction })
    await transaction.commit()
    return
  }
  await Promise.all([
    options.query(sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`),
    options.query(sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`),
    // lock-reason: prevents: double claim; writer: the other worker
  ])
}
