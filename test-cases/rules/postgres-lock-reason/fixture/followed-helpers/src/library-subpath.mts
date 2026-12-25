// A subpath of the library module is the library: a declared function imported
// from it is read, and so is its transaction function's unread callback.
import { beginTransaction, type TransactionQuery } from '@app/db'
import { cursorRows, transaction } from '@app/db/pg'

declare function runClaim(inner: TransactionQuery): Promise<void>

async function subpathHelper(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query })
}

// Not plain, so it is not followed into a callback that is read. With a callback
// nothing reads, the call is reported as not resolved.
async function labelled(query: TransactionQuery) {
  const label = 'claim'
  const next = { query, label }
  await transaction(next, runClaim)
}

async function member(options: { query: TransactionQuery }) {
  const next = { query: options.query }
  await transaction(next, runClaim)
}

export async function subpathOpened() {
  await using query = await beginTransaction()
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query })
}

export async function subpathHelperCall() {
  await using query = await beginTransaction()
  await subpathHelper(query)
}

export async function labelledCall() {
  await using query = await beginTransaction()
  await labelled(query)
}

export async function memberCall() {
  await using query = await beginTransaction()
  await member({ query })
}
