// An object built once that holds the transaction is followed like the inline
// form. Each form is here three times: with a helper that is quiet, with one
// whose lock has no reason, and with one whose lock no check reads.
import { beginTransaction, transaction, type TransactionQuery } from '@app/db'
import { bareLeaf, unreadLeaf, writeLeaf } from './built-leaves.mts'

type Options = { query?: TransactionQuery }

async function copied(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await writeLeaf(next)
}
async function copiedBare(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await bareLeaf(next)
}
async function copiedUnread(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await unreadLeaf(next) // reported
}

async function orEmpty(options: Options) {
  const next = options ?? {}
  await writeLeaf(next)
  await writeLeaf(options || {})
}
async function orEmptyBare(options: Options) {
  const next = options ?? {}
  await bareLeaf(next)
}
async function orEmptyUnread(options: Options) {
  await unreadLeaf(options ?? {}) // reported
}

async function withClient(query: TransactionQuery) {
  await writeLeaf({ query, client: query.client })
}
async function withClientBare(query: TransactionQuery) {
  await bareLeaf({ query, client: query.client })
}
async function withClientUnread(query: TransactionQuery) {
  await unreadLeaf({ query, client: query.client }) // reported
}

async function changed(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  next.query = query // reported
  await writeLeaf(next)
}

export async function quiet() {
  await using query = await beginTransaction()
  await copied({}, query)
}
export async function quietOrEmpty() {
  await using query = await beginTransaction()
  await orEmpty({ query })
}
export async function quietWithClient() {
  await using query = await beginTransaction()
  await withClient(query)
}
export async function bare() {
  await using query = await beginTransaction()
  await copiedBare({}, query)
}
export async function bareOrEmpty() {
  await using query = await beginTransaction()
  await orEmptyBare({ query })
}
export async function bareWithClient() {
  await using query = await beginTransaction()
  await withClientBare(query)
}
export async function unread() {
  await using query = await beginTransaction()
  await copiedUnread({}, query) // reported
}
export async function unreadOrEmpty() {
  await using query = await beginTransaction()
  await orEmptyUnread({ query }) // reported
}
export async function unreadWithClient() {
  await using query = await beginTransaction()
  await withClientUnread(query) // reported
}
export async function changedCopy() {
  await using query = await beginTransaction()
  await changed({}, query) // reported
}

// The object is the first argument of the library's `transaction`.
async function joined(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction(next, async (inner) => {
    await inner('SELECT id FROM jobs')
    await inner('SELECT id FROM owners')
  })
}
async function joinedBare(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction(next, async (inner) => {
    await inner('SELECT id FROM slots FOR UPDATE')
  })
}
async function onlyQueryBare(query: TransactionQuery) {
  const next = { query }
  await transaction(next, async (inner) => {
    await inner('SELECT id FROM runs FOR UPDATE')
  })
}
async function spreadBare(options: Options) {
  const next = { ...options }
  await transaction(next, async (inner) => {
    await inner('SELECT id FROM leases FOR UPDATE')
  })
}

export async function joinedCall() {
  await using query = await beginTransaction()
  await joined({}, query)
}
export async function joinedBareCall() {
  await using query = await beginTransaction()
  await joinedBare({}, query) // reported
}
export async function onlyQueryBareCall() {
  await using query = await beginTransaction()
  await onlyQueryBare(query) // reported
}
export async function spreadBareCall() {
  await using query = await beginTransaction()
  await spreadBare({ query }) // reported
}

// The object built once is spread beside another option, or the callback is a
// `function`.
async function respread(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction({ ...next, label: 'claim' }, async (inner) => {
    await inner('SELECT id FROM claims FOR UPDATE')
  })
}
async function classic(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction(next, async function (inner) {
    await inner('SELECT id FROM grants FOR UPDATE')
  })
}
export async function respreadCall() {
  await using query = await beginTransaction()
  await respread({}, query) // reported
}
export async function classicCall() {
  await using query = await beginTransaction()
  await classic({}, query) // reported
}
