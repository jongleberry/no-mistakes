// Every helper here is read or trusted, so the calls get no advisory.
import { beginTransaction, savepoint, type TransactionQuery } from '@app/db'
import { chainCursor, updateCursor } from './cursor.mts'
import { claimJob, claimReasoned } from './claim.mts'
import { bumpUntyped } from './untyped.mts'
import { touchOutside } from '../outside/helpers.mts'

async function localUpdate(id: string, query: TransactionQuery) {
  await query('UPDATE jobs SET local = true WHERE id = $1', [id])
}

export async function followed(id: string) {
  await using query = await beginTransaction()
  await updateCursor(id, query)
  await localUpdate(id, query)
  await chainCursor(id, query)
  await claimJob(id, query)
  await claimReasoned(id, query)
  await touchOutside(id, query)
  await bumpUntyped(id, query)
  // A function of the configured database package is a trusted library call.
  await savepoint(query)
  await query.commit()
}
