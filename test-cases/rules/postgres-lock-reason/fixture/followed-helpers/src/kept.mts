// Some SQL behind each of these calls is judged nowhere else.
import { beginTransaction, type TransactionQuery } from '@app/db'
import { audit } from '@app/audit'
import { buildSql } from '@app/builder'
import { updateCursor } from './cursor.mts'
import { gone } from './gone.mts'
import {
  handOff,
  lockThroughAdapter,
  partlyRead,
  remember,
} from './unread.mts'
import { lockUntyped } from './untyped.mts'

export async function handedToPackage(id: string) {
  await using query = await beginTransaction()
  await handOff(id, query)
}

export async function partly(id: string) {
  await using query = await beginTransaction()
  await partlyRead(id, query)
}

export async function partlyAgain(id: string) {
  await using query = await beginTransaction()
  await partlyRead(id, query)
}

export async function handedToAdapter(adapter: {
  lock(query: TransactionQuery): Promise<void>
}) {
  await using query = await beginTransaction()
  await lockThroughAdapter(adapter, query)
}

export async function stored() {
  await using query = await beginTransaction()
  await remember(query)
}

export async function untypedLock(id: string) {
  await using query = await beginTransaction()
  await lockUntyped(id, query)
}

export async function missingImport(id: string) {
  await using query = await beginTransaction()
  await gone(id, query)
}

export async function optionalCall(
  id: string,
  optional?: typeof updateCursor,
) {
  await using query = await beginTransaction()
  await optional?.(id, query)
}

export async function spreadCall(rest: [string]) {
  await using query = await beginTransaction()
  await updateCursor(...rest, query)
}

export async function parameter(
  id: string,
  step: (id: string, query: TransactionQuery) => Promise<void>,
) {
  await using query = await beginTransaction()
  await step(id, query)
}

export async function packageFunction(id: string) {
  await using query = await beginTransaction()
  await audit(id, query)
}

export async function direct(id: string) {
  await using query = await beginTransaction()
  await query(buildSql(id))
}
