import type { TxQuery } from '@db/client'
import { QUERIES, QUIET_QUERIES } from './record-constants.mts'

export function importedRecord(query: TxQuery, kind: 'paged' | 'pagedAlt') {
  return query(`SELECT id FROM rooms ${QUERIES[kind]}`)
}

export function importedRecordQuiet(query: TxQuery, kind: 'first' | 'second') {
  return query(`SELECT id FROM rooms ${QUIET_QUERIES[kind]}`)
}
