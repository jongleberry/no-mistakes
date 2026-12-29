// Forms of an object built once that are not followed as plain: a spread,
// another built object inside it, a member read back, or a namespace call.
// Spread joins, member returns and namespace tx calls report; `spreadHeld` and object-in-object are quiet.
import * as db from '@app/db'
import { beginTransaction, transaction, type TransactionQuery } from '@app/db'
import { writeLeaf } from './built-leaves.mts'

type Options = { query?: TransactionQuery }
declare function runClaim(inner: TransactionQuery): Promise<void>

async function spreadHeld(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await writeLeaf(next)
}

async function spreadJoined(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction(next, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

async function spreadNamespace(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await db.transaction(next, runClaim)
}

async function plainNamespace(query: TransactionQuery) {
  const next = { query }
  await db.transaction(next, runClaim)
}

async function spreadReturned(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  return next.query
}

async function plainReturned(query: TransactionQuery) {
  const next = { query }
  return next.query
}

async function objectInObject(query: TransactionQuery) {
  const inner = { query }
  const next = { query, inner }
  await writeLeaf(next)
}

export async function spreadHeldCall() {
  await using query = await beginTransaction()
  await spreadHeld({}, query)
}

export async function spreadJoinedCall() {
  await using query = await beginTransaction()
  await spreadJoined({}, query)
}

export async function spreadNamespaceCall() {
  await using query = await beginTransaction()
  await spreadNamespace({}, query)
}

export async function plainNamespaceCall() {
  await using query = await beginTransaction()
  await plainNamespace(query)
}

export async function spreadReturnedCall() {
  await using query = await beginTransaction()
  await spreadReturned({}, query)
}

export async function plainReturnedCall() {
  await using query = await beginTransaction()
  await plainReturned(query)
}

export async function objectInObjectCall() {
  await using query = await beginTransaction()
  await objectInObject(query)
}

// A rest that took `query` out cannot supply it, so both calls below are quiet.
async function restBeside(options: Options) {
  const { query, ...rest } = options
  await transaction({ query, ...rest }, async (inner) => {
    await inner('SELECT id FROM jobs')
  })
}

async function restAlone(options: Options) {
  const { query, ...rest } = options
  await transaction({ ...rest }, async (inner) => {
    await inner('SELECT id FROM jobs')
  })
}

export async function restBesideCall() {
  await using query = await beginTransaction()
  await restBeside({ query })
}

export async function restAloneCall() {
  await using query = await beginTransaction()
  await restAlone({ query })
}
