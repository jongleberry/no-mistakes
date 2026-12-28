import sql from 'sql-template-strings'
export function updateAck(ackId: string, outcome: 'ok' | 'failed') {
  return sql`UPDATE acks SET outcome = ${outcome} WHERE id = ${ackId} RETURNING id, exhausted_at, false AS escalated`
}
export function insertEscalation(kind: string, noticeId: string, ackId: string) {
  return sql`INSERT INTO escalations (kind, notice_id, ack_id) VALUES (${kind}, ${noticeId}, ${ackId})`
}
export const importedLock = sql`FOR UPDATE`
export function helper(value) { return sql`SELECT id FROM members WHERE id = ${value}` }
export function selectRow() { return sql`SELECT id, options, a FROM members` }
