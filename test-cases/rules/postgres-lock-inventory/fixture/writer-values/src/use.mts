import { beginTransaction, write } from '@data-stores/psql'
import { getRecord, getIdentity, observe, getIntentOwner, getCustomer } from './data.mts'
import { selectOwner, lockOwner } from './queries.mts'

export async function run(id, context, key) {
  const record = await getRecord(id)
  const identity = getIdentity(id, record.live, context)
  observe(record)
  observe(identity)
  const ownerId = typeof record.owner === 'string' ? record.owner : record.owner.id
  const { rows } = await write(selectOwner(identity, ownerId)) // CLEAN
  const bound = rows[0] as { userId: string } | undefined
  const intent = !bound && key ? await getIntentOwner({ key, kind: identity.kind }) : null
  const customer = bound || intent ? null : await getCustomer(ownerId)
  const userId = bound?.userId ?? intent ?? (customer && !('deleted' in customer && customer.deleted) ? customer.metadata?.userId : null)
  if (!userId) throw new Error('no owner')
  await using transaction = await beginTransaction()
  await transaction(lockOwner(userId)) // LOCK
}
