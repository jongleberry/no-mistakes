// The configuration declares which argument of a library function is SQL. It is
// read like executor SQL; when it cannot be read in full, or something else
// passed is unknown, the call keeps its advisory.
import { advisoryLock, beginTransaction, cursorRows, namedRows, tryLock, type TransactionQuery } from '@app/db'
import sql from 'sql-template-strings'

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

// An option that stands beside the transaction is not the transaction.
type Scan = { query: TransactionQuery; batchSize: number }

async function scanBeside(options: Scan) {
  await cursorRows('SELECT id FROM jobs', { query: options.query, batchSize: options.batchSize })
}
async function scanBesideBare(options: Scan) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query: options.query, batchSize: options.batchSize })
}
async function scanHeldClient(options: { query: TransactionQuery; client: unknown }) {
  await cursorRows('SELECT id FROM jobs', { client: options.client })
}
export async function beside() {
  await using query = await beginTransaction()
  await scanBeside({ query, batchSize: 10 })
}
export async function besideBare() {
  await using query = await beginTransaction()
  await scanBesideBare({ query, batchSize: 10 }) // reported
}
export async function heldClient() {
  await using query = await beginTransaction()
  await scanHeldClient({ query, client: query.client })
}

// `advisoryLock` is declared without a statement, so its label is not read.
async function named(query: TransactionQuery) {
  await advisoryLock('nightly billing', { query })
}
export async function labelled() {
  await using query = await beginTransaction()
  await advisoryLock('nightly billing', { query })
  await named(query)
}

// A first argument that is not SQL written at the call is not read. The inventory
// stays quiet, and a caller keeps its advisory unless the value is an object.
declare function hashKey(id: string): number
const JOBS = 'SELECT id FROM jobs'

async function keyed(userId: string, query: TransactionQuery) {
  await advisoryLock(hashKey(userId), { query })
}
async function keyedLocal(userId: string, query: TransactionQuery) {
  const key = hashKey(userId)
  await advisoryLock(key, { query })
}
async function loaded(userId: string, query: TransactionQuery) {
  const user = await query('SELECT id FROM users')
  await cursorRows(user.id, { query })
}
async function inserted(row: { id: string }, query: TransactionQuery) {
  await cursorRows({ id: row.id }, { query })
}
async function constant(query: TransactionQuery) {
  await cursorRows(JOBS, { query })
}
// Written SQL with a value.
async function tagged(ownerId: string, query: TransactionQuery) {
  await cursorRows(sql`SELECT id FROM items WHERE owner_id = ${ownerId}`, { client: query.client })
}
export async function unwritten() {
  await using query = await beginTransaction()
  await keyed('a', query)
  await keyedLocal('a', query)
  await loaded('a', query)
  await inserted({ id: 'a' }, query)
  await constant(query)
  await tagged('a', query)
}

// A key is never SQL, however it is written. `advisoryLock` is declared without
// a statement, so its callers are quiet.
async function claimKeyed(userId: string, user: { tenantId: string }, query: TransactionQuery) {
  await advisoryLock(`${hashKey(userId)}:claim`, { query })
  await advisoryLock(`${user.tenantId}:billing`, { query })
  await advisoryLock(`${userId} nightly`, { query })
  await advisoryLock('refresh totals', { query })
}
export async function keys() {
  await using query = await beginTransaction()
  await claimKeyed('a', { tenantId: 'a' }, query)
}

// `tryLock` is not declared: any argument may be SQL, so the caller keeps its
// advisory and the inventory stays quiet.
async function tryKeyed(userId: string, query: TransactionQuery) {
  await tryLock(`${hashKey(userId)}:claim`, { query })
  await tryLock(`${userId} nightly`, { query })
}
export async function undeclaredKeys() {
  await using query = await beginTransaction()
  await tryKeyed('a', query) // reported
}

// The declared argument is read wherever it stands.
async function second(query: TransactionQuery) {
  await namedRows('claim jobs', 'SELECT id FROM jobs FOR UPDATE', { query }) // reported
}
export async function secondArgument() {
  await using query = await beginTransaction()
  await second(query)
}
export async function secondDirect() {
  await using query = await beginTransaction()
  await namedRows('claim jobs', 'SELECT id FROM jobs FOR UPDATE', { query }) // reported
}

// A transaction held in options is not proven where the SQL is written. The
// declared argument is still the one that is judged.
async function held(options: { query: TransactionQuery }) {
  await namedRows('claim jobs', 'SELECT id FROM jobs FOR UPDATE', { query: options.query }) // reported
}
async function heldDynamic(options: { query: TransactionQuery }) {
  await namedRows('claim jobs', `SELECT id FROM jobs ${filter()}`, { query: options.query })
}
export async function secondHeld() {
  await using query = await beginTransaction()
  await held({ query })
}
export async function secondHeldDynamic() {
  await using query = await beginTransaction()
  await heldDynamic({ query }) // reported
}
