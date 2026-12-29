import { beginTransaction } from '@data-stores/psql'
import { insertEscalation, updateAck } from './ack-sql.mts'
type Ack = { id: string; exhausted_at: Date | null; escalated: boolean }
export async function record(kind: string, noticeId: string, ackId: string): Promise<Ack> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  const updated = updatedRows[0]
  if (updated.exhausted_at) {
    await transaction(insertEscalation(kind, noticeId, updated.id))
    updated.escalated = true
  }
  await transaction.commit()
  return updated
}
