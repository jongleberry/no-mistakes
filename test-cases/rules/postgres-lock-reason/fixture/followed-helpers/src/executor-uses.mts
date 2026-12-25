// What a helper does with the transaction besides running SQL on it.
import {
  beginTransaction,
  one,
  record,
  savepoint,
  type TransactionQuery,
} from '@app/db'

const jobs = 'jobs'

async function clientQuery(tx: TransactionQuery) {
  await tx.client().query('SELECT id FROM jobs FOR UPDATE')
}

async function clientKept(tx: TransactionQuery) {
  const client = tx.client()
  await client.query('SELECT id FROM jobs FOR UPDATE')
}

async function builder(tx: TransactionQuery) {
  await tx.select().from(jobs).for('update')
}

function handBack(tx: TransactionQuery) {
  return tx
}

function wrap(tx: TransactionQuery) {
  return { run: tx }
}

const same = (tx: TransactionQuery) => tx

async function libraryInside(tx: TransactionQuery) {
  await one(tx, 'SELECT id FROM jobs FOR UPDATE')
}

async function commits(tx: TransactionQuery) {
  await tx('UPDATE jobs SET seen = true')
  await tx.commit()
}

function releases(tx: TransactionQuery) {
  tx.release()
}

async function asks(tx: TransactionQuery) {
  if (tx.isOpen()) {
    await tx('UPDATE jobs SET open = true')
  }
}

async function saves(tx: TransactionQuery) {
  await savepoint(tx)
  await savepoint(tx, 'sp1')
  await record(tx, jobs)
}

export async function throughClient() {
  await using query = await beginTransaction()
  await clientQuery(query)
}

export async function throughKeptClient() {
  await using query = await beginTransaction()
  await clientKept(query)
}

export async function throughBuilder() {
  await using query = await beginTransaction()
  await builder(query)
}

export async function returned() {
  await using query = await beginTransaction()
  await handBack(query).run('SELECT id FROM jobs FOR UPDATE')
}

export async function returnedInObject() {
  await using query = await beginTransaction()
  await wrap(query).run('SELECT id FROM jobs FOR UPDATE')
}

export async function returnedByArrow() {
  await using query = await beginTransaction()
  await same(query).run('SELECT id FROM jobs FOR UPDATE')
}

export async function textToLibrary() {
  await using query = await beginTransaction()
  await one(query, 'SELECT id FROM jobs FOR UPDATE')
}

export async function textToLibraryInHelper() {
  await using query = await beginTransaction()
  await libraryInside(query)
}

export async function committed() {
  await using query = await beginTransaction()
  await commits(query)
}

export async function released() {
  await using query = await beginTransaction()
  releases(query)
}

export async function asked() {
  await using query = await beginTransaction()
  await asks(query)
}

export async function saved() {
  await using query = await beginTransaction()
  await saves(query)
}

export async function namedSavepoint() {
  await using query = await beginTransaction()
  await savepoint(query, 'sp1')
}

const lockJobs = 'SELECT id FROM jobs FOR UPDATE'
const label = 'sp1'

async function constantInside(tx: TransactionQuery) {
  await one(tx, lockJobs)
}

export async function constantToLibrary() {
  await using query = await beginTransaction()
  await one(query, lockJobs)
}

export async function constantToLibraryInHelper() {
  await using query = await beginTransaction()
  await constantInside(query)
}

export async function labelConstant() {
  await using query = await beginTransaction()
  await savepoint(query, label)
}
