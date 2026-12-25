// The same uses in the function that opens the transaction: what raises nothing
// in a helper raises nothing here, and only the last function is a gap.
import assert from 'node:assert'
import { advisoryLock, beginTransaction, cursorRows, transaction } from '@app/db'

const running = new Map<unknown, string>()

export async function assertOpened() {
  await using query = await beginTransaction()
  assert(query.client)
  await query.commit()
}

export async function mapKeyOpened() {
  await using query = await beginTransaction()
  running.get(query.client)
  await query.commit()
}

export async function thrownOpened() {
  await using query = await beginTransaction()
  throw new Error(query)
}

export async function keyOpened() {
  await using query = await beginTransaction()
  await advisoryLock('nightly billing', { query })
}

export async function declaredOpened() {
  await using query = await beginTransaction()
  await cursorRows('SELECT id FROM jobs', { query })
  await cursorRows('SELECT id FROM jobs', query)
}

export async function builtOpened() {
  await using query = await beginTransaction()
  const next = { query }
  await transaction(next, async (inner) => {
    await inner('SELECT id FROM jobs')
  })
}

export async function gapOpened() {
  await using query = await beginTransaction()
  const repository = new Repository(query)
  await repository.claim()
}
