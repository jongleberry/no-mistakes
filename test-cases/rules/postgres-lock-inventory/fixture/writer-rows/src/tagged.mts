import sql from 'sql-template-strings'
import { beginTransaction } from '@data-stores/psql'
import { importedLock, insertEscalation, updateAck } from './ack-sql.mts'
type Ack = { id: string; exhausted_at: Date | null; escalated: boolean }

export async function singleAfter(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  const updated = updatedRows[0]
  if (updated.exhausted_at) {
    await transaction(insertEscalation(kind, noticeId, updated.id)) // CLEAN
    updated.escalated = true
  }
  await transaction.commit()
}

export async function singleBefore(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  const updated = updatedRows[0]
  if (updated.exhausted_at) {
    updated.escalated = true
    await transaction(insertEscalation(kind, noticeId, updated.id)) // CLEAN
  }
  await transaction.commit()
}

export async function singleLiteral(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  const updated = updatedRows[0]
  if (updated.exhausted_at) {
    updated.id = 'x'
    await transaction(insertEscalation(kind, noticeId, updated.id)) // CLEAN
  }
  await transaction.commit()
}

export async function singleFragment(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  const updated = updatedRows[0]
  if (updated.exhausted_at) {
    updated.id = importedLock
    await transaction(insertEscalation(kind, noticeId, updated.id)) // GAP
  }
  await transaction.commit()
}

export async function singleSibling(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  const updated = updatedRows[0]
  if (updated.exhausted_at) {
    updated.escalated = importedLock
    await transaction(insertEscalation(kind, noticeId, updated.id)) // CLEAN
  }
  await transaction.commit()
}

export async function eachAfter(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  for (const updated of updatedRows) {
    await transaction(insertEscalation(kind, noticeId, updated.id)) // CLEAN
    updated.escalated = true
  }
  await transaction.commit()
}

export async function eachBefore(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  for (const updated of updatedRows) {
    updated.escalated = true
    await transaction(insertEscalation(kind, noticeId, updated.id)) // CLEAN
  }
  await transaction.commit()
}

export async function eachLiteral(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  for (const updated of updatedRows) {
    updated.id = 'x'
    await transaction(insertEscalation(kind, noticeId, updated.id)) // CLEAN
  }
  await transaction.commit()
}

export async function eachFragment(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  for (const updated of updatedRows) {
    updated.id = importedLock
    await transaction(insertEscalation(kind, noticeId, updated.id)) // GAP
  }
  await transaction.commit()
}

export async function eachSibling(kind: string, noticeId: string, ackId: string): Promise<void> {
  await using transaction = await beginTransaction()
  const { rows: updatedRows } = await transaction<Ack>(updateAck(ackId, 'failed'))
  for (const updated of updatedRows) {
    updated.escalated = importedLock
    await transaction(insertEscalation(kind, noticeId, updated.id)) // CLEAN
  }
  await transaction.commit()
}
