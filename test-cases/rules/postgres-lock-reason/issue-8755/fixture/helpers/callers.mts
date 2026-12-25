import { beginTransaction } from '@app/db'
import {
  claimFiltered,
  claimMaybeEmpty,
  claimUntyped,
  maybeEmptyUntyped,
  readColumns,
  touchFiltered,
  touchUntyped,
} from './jobs.mts'

// The helper's statement is read, or reported, in its own file.
export async function filtered(mine: boolean) {
  await using query = await beginTransaction()
  await touchFiltered(mine, query)
}

export async function lockInHelper(mine: boolean) {
  await using query = await beginTransaction()
  await claimFiltered(mine, query)
}

export async function maybeEmpty(mine: boolean) {
  await using query = await beginTransaction()
  await claimMaybeEmpty(mine, query)
}

export async function columns() {
  await using query = await beginTransaction()
  await readColumns(query)
}

// Read in full, and nothing in it needs a reason.
export async function untyped(mine: boolean) {
  await using query = await beginTransaction()
  await touchUntyped(mine, query)
}

// No other place reports the helper's lock, or its incomplete statement.
export async function untypedLock(mine: boolean) {
  await using query = await beginTransaction()
  await claimUntyped(mine, query)
}

export async function untypedMaybeEmpty(mine: boolean) {
  await using query = await beginTransaction()
  await maybeEmptyUntyped(mine, query)
}
