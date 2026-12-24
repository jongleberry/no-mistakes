// Two or more helper calls in one transaction: each one is judged, not only the
// first. The reported line is the call with SQL no check reads. The helpers are
// local, so the first call is the one the file records.
import { beginTransaction, type TransactionQuery } from '@app/db'
import { audit } from '@app/audit'
import { gone } from './gone.mts'

async function touch(id: string, query: TransactionQuery) {
  await query('UPDATE jobs SET seen = true WHERE id = $1', [id])
}

async function mark(id: string, query: TransactionQuery) {
  await query('UPDATE jobs SET marked = true WHERE id = $1', [id])
}

// No executor type on `query`, so no check reads this lock where it is written.
async function claim(id, query) {
  await query('SELECT id FROM jobs WHERE id = $1 FOR UPDATE', [id])
}

export async function thenUntypedLock(id: string) {
  await using query = await beginTransaction()
  await touch(id, query)
  await claim(id, query)
}

export async function thenPackage(id: string) {
  await using query = await beginTransaction()
  await touch(id, query)
  await audit(id, query)
}

export async function thenAdapter(
  id: string,
  adapter: { lock(query: TransactionQuery): Promise<void> },
) {
  await using query = await beginTransaction()
  await touch(id, query)
  await adapter.lock(query)
}

export async function thenOptional(
  id: string,
  optional?: typeof touch,
) {
  await using query = await beginTransaction()
  await touch(id, query)
  await optional?.(id, query)
}

export async function thenSpread(id: string, rest: [string]) {
  await using query = await beginTransaction()
  await touch(id, query)
  await touch(...rest, query)
}

export async function thenMissing(id: string) {
  await using query = await beginTransaction()
  await touch(id, query)
  await gone(id, query)
}

export async function twoUnread(id: string) {
  await using query = await beginTransaction()
  await audit(id, query)
  await gone(id, query)
}

export async function lastOfThree(id: string) {
  await using query = await beginTransaction()
  await touch(id, query)
  await mark(id, query)
  await audit(id, query)
}

export async function allRead(id: string) {
  await using query = await beginTransaction()
  await touch(id, query)
  await mark(id, query)
  await mark(id, query)
}

export async function afterPlainQuery(id: string) {
  await using query = await beginTransaction()
  await query('UPDATE jobs SET seen = true WHERE id = $1', [id])
  await claim(id, query)
}
