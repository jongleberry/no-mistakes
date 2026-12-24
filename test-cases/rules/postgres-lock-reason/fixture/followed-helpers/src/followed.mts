// Every helper here is read, trusted or left out on purpose: no advisory.
// Each call has its own transaction; `two-calls.mts` covers a second call.
import {
  beginTransaction,
  onCommit,
  savepoint,
  type TransactionQuery,
} from '@app/db'
import { moveCursor } from './barrel.mts'
import {
  chainCursor,
  ignoreTransaction,
  touchArrow,
  updateCursor,
} from './cursor.mts'
import { claimJob, claimReasoned } from './claim.mts'
import { bumpUntyped } from './untyped.mts'

async function localUpdate(id: string, query: TransactionQuery) {
  await query('UPDATE jobs SET local = true WHERE id = $1', [id])
}

export async function imported(id: string) {
  await using query = await beginTransaction()
  await updateCursor(id, query)
}

export async function reExported(id: string) {
  await using query = await beginTransaction()
  await moveCursor(id, query)
}

export async function local(id: string) {
  await using query = await beginTransaction()
  await localUpdate(id, query)
}

export async function arrow(id: string) {
  await using query = await beginTransaction()
  await touchArrow(id, query)
}

export async function helperToHelper(id: string) {
  await using query = await beginTransaction()
  await chainCursor(id, query)
}

export async function ignored(id: string) {
  await using query = await beginTransaction()
  await ignoreTransaction(id, query)
}

export async function lockWithoutReason(id: string) {
  await using query = await beginTransaction()
  await claimJob(id, query)
}

export async function lockWithReason(id: string) {
  await using query = await beginTransaction()
  await claimReasoned(id, query)
}

export async function untypedWrite(id: string) {
  await using query = await beginTransaction()
  await bumpUntyped(id, query)
}

export async function notAwaited(id: string) {
  await using query = await beginTransaction()
  updateCursor(id, query)
}

export async function inParallel(id: string) {
  await using query = await beginTransaction()
  await Promise.all([updateCursor(id, query)])
}

export async function declaredInside(id: string) {
  async function inner(transactionQuery: TransactionQuery) {
    await transactionQuery('UPDATE jobs SET inner = true WHERE id = $1', [id])
  }
  await using query = await beginTransaction()
  await inner(query)
}

// Functions of the configured database package are trusted library calls.
export async function libraryCall() {
  await using query = await beginTransaction()
  await savepoint(query)
}

export async function libraryCallback() {
  await using query = await beginTransaction()
  await onCommit(query, async () => {})
}
