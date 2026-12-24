// SQL written at a call of a library function is read like executor SQL. When it
// cannot be read in full, or something else passed could be SQL, the call keeps
// its advisory.
import { beginTransaction, cursorRows, type TransactionQuery } from '@app/db'

declare function filter(): string

async function scan(query: TransactionQuery) {
  await cursorRows(`SELECT id FROM jobs`, { client: query.client, batchSize: 10 })
  await cursorRows('SELECT id FROM slots', query)
}
async function scanBare(query: TransactionQuery) {
  await cursorRows(`SELECT id FROM jobs FOR UPDATE`, { client: query.client }) // reported
}
async function scanReasoned(query: TransactionQuery) {
  // lock-reason: prevents: double claim; writer: the other worker
  await cursorRows(`SELECT id FROM jobs FOR UPDATE`, { client: query.client })
}
async function scanDynamic(query: TransactionQuery) {
  await cursorRows(`SELECT id FROM jobs ${filter()}`, { client: query.client }) // reported
}
async function scanExtra(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs', { client: query.client, after: filter() }) // reported
}

export async function quiet() {
  await using query = await beginTransaction()
  await scan(query)
}
export async function bare() {
  await using query = await beginTransaction()
  await scanBare(query)
}
export async function reasoned() {
  await using query = await beginTransaction()
  await scanReasoned(query)
}
export async function dynamic() {
  await using query = await beginTransaction()
  await scanDynamic(query) // reported
}
export async function extra() {
  await using query = await beginTransaction()
  await scanExtra(query) // reported
}

export async function direct() {
  await using query = await beginTransaction()
  await cursorRows('SELECT id FROM jobs', { query })
}
export async function directBare() {
  await using query = await beginTransaction()
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query }) // reported
}
export async function directReasoned() {
  await using query = await beginTransaction()
  // lock-reason: prevents: double claim; writer: the other worker
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query })
}
export async function directDynamic() {
  await using query = await beginTransaction()
  await cursorRows(`SELECT id FROM jobs ${filter()}`, { query }) // reported
}
