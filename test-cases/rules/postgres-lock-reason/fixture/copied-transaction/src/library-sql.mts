// Form 2: static SQL given to a library function.
import {
  beginTransaction,
  cursorRows,
  one,
  sql,
  streamCursor,
  type TransactionQuery,
} from '@app/db'
import { otherPkgCursor } from '@app/other'

declare function buildSql(ownerId: string): string
declare function pageLimit(): number

export async function staticCursor(ownerId: string) {
  await using query = await beginTransaction()
  await cursorRows(
    sql`SELECT id FROM items WHERE owner_id = ${ownerId}`,
    { client: query.client },
  )
}

export async function undeclaredLibraryCursor(ownerId: string) {
  await using query = await beginTransaction()
  for await (const row of streamCursor(
    sql`SELECT id FROM items WHERE owner_id = ${ownerId}`,
    { client: query.client, batchSize: pageLimit() },
  )) {
    void row
  }
}

export async function staticOne() {
  await using query = await beginTransaction()
  await one(query, 'SELECT id FROM items WHERE id = $1')
}

export async function reasonedCursorLock(ownerId: string) {
  await using query = await beginTransaction()
  // lock-reason: prevents: double read; writer: worker
  await cursorRows(
    sql`SELECT id FROM items WHERE owner_id = ${ownerId} FOR UPDATE`,
    { client: query.client },
  )
}

async function cursorInsideHelper(ownerId: string, tx: TransactionQuery) {
  await cursorRows(
    sql`SELECT id FROM items WHERE owner_id = ${ownerId}`,
    { client: tx.client },
  )
}

export async function helperCursor(ownerId: string) {
  await using query = await beginTransaction()
  await cursorInsideHelper(ownerId, query)
}

// Twins that must be reported.
export async function unreasonedCursorLock(ownerId: string) {
  await using query = await beginTransaction()
  await cursorRows(
    sql`SELECT id FROM items WHERE owner_id = ${ownerId} FOR UPDATE`,
    { client: query.client },
  )
}

export async function dynamicCursor(ownerId: string) {
  await using query = await beginTransaction()
  await cursorRows(buildSql(ownerId), { client: query.client })
}

export async function mixedCursor(ownerId: string) {
  await using query = await beginTransaction()
  await cursorRows(sql`SELECT id FROM items`, buildSql(ownerId), {
    client: query.client,
  })
}

export async function otherPackageCursor(ownerId: string) {
  await using query = await beginTransaction()
  await otherPkgCursor(
    sql`SELECT id FROM items WHERE owner_id = ${ownerId}`,
    { client: query.client },
  )
}
