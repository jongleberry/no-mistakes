import type { TxQuery } from '@db/client'

const ONE_LINE = 'ORDER BY id'

export function oneLineConstant(query: TxQuery) {
  return query(`SELECT id FROM rooms ${ONE_LINE}
    OFFSET 5`)
}

export function escapeInTemplate(query: TxQuery) {
  return query(`SELECT id FROM rooms\nORDER BY id\nOFFSET 5`)
}

export function templateLines(query: TxQuery) {
  return query(`
    SELECT id
    FROM rooms
    ORDER BY id
    OFFSET 5`)
}
