// An object built once that holds the transaction. A plain one is followed into
// the library; passing on one with a spread is an advisory. The first forms are each
// with one whose lock has no reason, and with one whose lock no check reads.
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
  await unreadLeaf(next) // reported at caller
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
  await unreadLeaf(options ?? {}) // reported at caller
}

async function withClient(query: TransactionQuery) {
  await writeLeaf({ query, client: query.client })
}
async function withClientBare(query: TransactionQuery) {
  await bareLeaf({ query, client: query.client })
}
async function withClientUnread(query: TransactionQuery) {
  await unreadLeaf({ query, client: query.client }) // reported at caller
}

async function changed(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  next.query = query // reported
  await writeLeaf(next)
}

export async function quiet() {
  await using query = await beginTransaction()
  await copied({}, query) // reported: a spread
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
  await copiedBare({}, query) // reported: a spread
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
  await joined({}, query) // reported: a spread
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

// Nothing reads what the library does with the object: the caller is told.
declare function runClaim(inner: TransactionQuery): Promise<void>
declare function outside(): TransactionQuery

async function namedCallback(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction(next, runClaim)
}
async function destructured(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction(next, async ({ run }) => {
    await run('SELECT id FROM jobs')
  })
}
async function relabelled(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction({ ...next, label: 'claim' }, async function (inner) {
    await inner('SELECT id FROM jobs')
  })
}
async function alone(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction(next)
}
async function withThird(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction(next, runClaim, 1)
}
// The later `query` wins, so the object's transaction is not the callback's.
async function overridden(options: Options, query: TransactionQuery) {
  const next = { ...options, query }
  await transaction({ ...next, query: outside() }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}
// A spread before the object hides which parameter receives it.
async function spreadFirst(options: Options, query: TransactionQuery, rest: string[]) {
  const next = { ...options, query }
  await writeLeaf(...rest, next)
}

export async function namedCallbackCall() {
  await using query = await beginTransaction()
  await namedCallback({}, query) // reported
}
export async function destructuredCall() {
  await using query = await beginTransaction()
  await destructured({}, query) // reported
}
export async function relabelledCall() {
  await using query = await beginTransaction()
  await relabelled({}, query) // reported: a spread
}
export async function aloneCall() {
  await using query = await beginTransaction()
  await alone({}, query) // reported
}
export async function withThirdCall() {
  await using query = await beginTransaction()
  await withThird({}, query) // reported
}
export async function overriddenCall() {
  await using query = await beginTransaction()
  await overridden({}, query) // reported
}
export async function spreadFirstCall() {
  await using query = await beginTransaction()
  await spreadFirst({}, query, []) // reported
}
