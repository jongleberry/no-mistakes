// Some SQL behind each of these calls is judged nowhere else.
import { beginTransaction, type TransactionQuery } from '@app/db'
import { audit } from '@app/audit'
import { buildSql } from '@app/builder'
import { handBack } from './cursor.mts'
import { handOff, partlyRead } from './unread.mts'
import { lockUntyped } from './untyped.mts'
import { buildOutside, truncatedOutside } from '../outside/helpers.mts'

export async function unreadHelpers(id: string, flags: boolean[]) {
  await using query = await beginTransaction()
  await buildOutside(id, query)
  await truncatedOutside(flags, query)
  await handOff(id, query)
  await partlyRead(id, query)
  await lockUntyped(id, query)
  await query.commit()
}

export async function secondCaller(id: string) {
  await using query = await beginTransaction()
  await partlyRead(id, query)
  await query.commit()
}

export async function returnedExecutor(id: string) {
  await using query = await beginTransaction()
  const same = await handBack(query)
  await same(buildSql(id))
  await query.commit()
}

export async function unknownCallees(
  id: string,
  step: (id: string, query: TransactionQuery) => Promise<void>,
) {
  await using query = await beginTransaction()
  await step(id, query)
  await audit(id, query)
  await query(buildSql(id))
  await query.commit()
}
