import type { TxQuery } from '@db/client'

const CLAUSES = {
  tail: '\nORDER BY id\nOFFSET 5',
  order: '\nORDER BY id\n',
} as const

export function objectMember(query: TxQuery) {
  return query(`SELECT id FROM rooms ${CLAUSES.tail}`)
}

export function afterObjectMember(query: TxQuery) {
  return query(`SELECT id FROM rooms ${CLAUSES.order}
    OFFSET 5`)
}
